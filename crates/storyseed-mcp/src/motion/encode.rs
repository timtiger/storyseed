//! In-process H.264 encoding and MP4 muxing. Optional foley uses the media processor.
use super::{ServerState, Shot};
use anyhow::{ensure, Context, Result};
use mp4::{AvcConfig, Mp4Config, Mp4Sample, Mp4Writer, TrackConfig};
use openh264::{
    encoder::{
        EncodedBitStream, Encoder, EncoderConfig, FrameRate, IntraFramePeriod, RateControlMode,
    },
    formats::{RgbaSliceU8, YUVBuffer},
    OpenH264API,
};
use rmcp::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    fs,
    io::{BufWriter, Seek, Write},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExportArgs {
    pub(crate) composition_id: String,
    /// New basename ending in .mp4 under the project's exports directory.
    pub(crate) filename: String,
}

pub(crate) struct Job {
    shot: Shot,
    destination: PathBuf,
    id: String,
}

impl ExportArgs {
    pub(crate) fn prepare(self, state: &ServerState) -> Result<Job> {
        self.prepare_timeline(state, None)
    }
    pub(crate) fn prepare_timeline(
        self,
        state: &ServerState,
        timeline: Option<&super::Timeline>,
    ) -> Result<Job> {
        let name = &self.filename;
        ensure!(
            name.len() > 4
                && name.to_ascii_lowercase().ends_with(".mp4")
                && !name.contains(['/', '\\', ':'])
                && !name.chars().any(char::is_control),
            "use a single MP4 filename, e.g. hello.mp4"
        );
        let project = state.project()?;
        let destination = crate::media::export_dir(project)?.join(name);
        ensure!(!destination.try_exists()?, "file exists, choose a new name");
        Ok(Job {
            shot: match timeline {
                Some(t) => Shot::prepared(state, &self.composition_id, t)?,
                None => Shot::snapshot(state, &self.composition_id)?,
            },
            destination,
            id: self.composition_id,
        })
    }
}

// OpenH264 emits Annex B. AVC in MP4 stores the parameter sets in avcC
// and prefixes each remaining NAL with its big-endian length.
#[derive(Default)]
struct Headers {
    sps: Vec<u8>,
    pps: Vec<u8>,
}

const TICKS: u32 = 1000;

impl Headers {
    fn sample(&mut self, stream: &EncodedBitStream<'_>, frame: u32) -> Result<Mp4Sample> {
        let mut bytes = Vec::new();
        let mut picture = false;
        let mut sync = false;
        for i in 0..stream.num_layers() {
            let layer = stream.layer(i).context("missing AVC layer")?;
            for j in 0..layer.nal_count() {
                let raw = layer.nal_unit(j).context("missing AVC unit")?;
                let unit = raw
                    .strip_prefix(&[0, 0, 0, 1])
                    .or_else(|| raw.strip_prefix(&[0, 0, 1]))
                    .context("missing Annex B start code")?;
                let kind = unit.first().context("empty AVC unit")? & 31;
                match kind {
                    7 | 8 => {
                        let header = if kind == 7 {
                            &mut self.sps
                        } else {
                            &mut self.pps
                        };
                        ensure!(
                            header.is_empty() || header == unit,
                            "AVC parameters changed mid-shot"
                        );
                        if header.is_empty() {
                            header.extend_from_slice(unit);
                        }
                        continue;
                    }
                    1 | 5 => {
                        picture = true;
                        sync |= kind == 5;
                    }
                    _ => {}
                }
                bytes.extend_from_slice(&u32::try_from(unit.len())?.to_be_bytes());
                bytes.extend_from_slice(unit);
            }
        }
        ensure!(picture, "encoder skipped frame {frame}");
        ensure!(
            frame != 0 || (sync && self.sps.len() >= 4 && !self.pps.is_empty()),
            "invalid first AVC frame"
        );
        Ok(Mp4Sample {
            start_time: u64::from(frame) * u64::from(TICKS),
            duration: TICKS,
            rendering_offset: 0,
            is_sync: sync,
            bytes: bytes.into(),
        })
    }
}

impl Shot {
    fn encode(&self, output: impl Write + Seek) -> Result<()> {
        let fps = self.timeline.fps;
        let config = EncoderConfig::new()
            .max_frame_rate(FrameRate::from_hz(fps as f32))
            .intra_frame_period(IntraFramePeriod::from_num_frames(fps * 2))
            .num_threads(1)
            .rate_control_mode(RateControlMode::Off)
            .skip_frames(false);
        let mut encoder = Encoder::with_api_config(OpenH264API::from_source(), config)?;
        // The track and movie clocks use the same exact number of ticks per frame,
        // including frame rates like 23 and 29 that do not divide a millisecond clock.
        let clock = fps * TICKS;
        let mut file = BufWriter::new(output);
        let mut movie = Mp4Writer::write_start(
            &mut file,
            &Mp4Config {
                major_brand: "isom".parse()?,
                minor_version: 512,
                compatible_brands: vec![
                    "isom".parse()?,
                    "iso2".parse()?,
                    "avc1".parse()?,
                    "mp41".parse()?,
                ],
                timescale: clock,
            },
        )?;
        let mut headers = Headers::default();
        let size = (self.width as usize, self.height as usize);
        let mut yuv = YUVBuffer::new(size.0, size.1);
        let mut previous = Vec::new();
        for frame in 0..self.timeline.frames {
            let poses = self.poses(frame)?;
            if poses != previous
                || self.timeline.camera.is_some()
                || !self.timeline.lights.is_empty()
            {
                let pixels = self.render(frame, &poses)?.0.render();
                yuv.read_rgba8(RgbaSliceU8::new(&pixels, size));
                previous = poses;
            }
            let stream = encoder
                .encode(&yuv)
                .with_context(|| format!("encoding frame {frame}"))?;
            let sample = headers.sample(&stream, frame)?;
            if frame == 0 {
                let mut track = TrackConfig::from(AvcConfig {
                    width: self.width as u16,
                    height: self.height as u16,
                    seq_param_set: headers.sps.clone(),
                    pic_param_set: headers.pps.clone(),
                });
                track.timescale = clock;
                movie.add_track(&track)?;
            }
            movie.write_sample(1, &sample)?;
        }
        movie.write_end()?;
        file.flush()?;
        Ok(())
    }
}

impl Job {
    pub(crate) fn destination(&self) -> &std::path::Path {
        &self.destination
    }
    pub(crate) fn run(self) -> Result<Value> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = self
            .destination
            .parent()
            .context("missing export directory")?
            .join(format!(
                ".render-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
        fs::create_dir(&dir)?;
        let tmp = dir.join("render.mp4");
        let pcm = dir.join("effects.pcm");
        let mixed = dir.join("mixed.mp4");
        let result = (|| -> Result<u64> {
            self.shot.encode(fs::File::create_new(&tmp)?)?;
            let output = if let Some(samples) = self.shot.effects() {
                let mut writer = BufWriter::new(fs::File::create_new(&pcm)?);
                for sample in samples {
                    writer.write_all(&sample.to_le_bytes())?;
                }
                writer.flush()?;
                drop(writer);
                crate::media::attach_effects(&tmp, &pcm, &mixed)?;
                &mixed
            } else {
                &tmp
            };
            let bytes = fs::metadata(output)?.len();
            ensure!(bytes > 0, "empty MP4");
            // Atomic publication with no overwrite even for concurrent render jobs.
            fs::hard_link(output, &self.destination)
                .context("cannot create output, check filename and hard link support")?;
            Ok(bytes)
        })();
        let _ = fs::remove_file(tmp);
        let _ = fs::remove_file(pcm);
        let _ = fs::remove_file(mixed);
        let _ = fs::remove_dir(dir);
        let bytes = result?;
        Ok(
            json!({"saved":true,"path":self.destination,"composition_id":self.id,
            "encoder":"openh264","width":self.shot.width,"height":self.shot.height,"fps":self.shot.timeline.fps,
            "frames":self.shot.timeline.frames,"bytes":bytes}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn exact_clock_and_random_access_for_held_frames() -> Result<()> {
        // Non-macroblock-aligned, portrait, with a frame rate that doesn't divide 1000.
        let canvas = crate::Canvas::new(322, 378, 72, Some("#CADDED"))?;
        let timeline = serde_json::from_value(json!({
            "fps": 23, "frames": 48,
            "actors": [{"id":"guest","x":50,"ground":90,"height":65}]
        }))?;
        let mut output = Cursor::new(Vec::new());
        Shot::new(&canvas, &timeline)?.encode(&mut output)?;
        let size = output.position();
        output.set_position(0);
        let mut movie = mp4::Mp4Reader::read_header(output, size)?;
        let track = &movie.tracks()[&1];
        assert_eq!((track.width(), track.height()), (322, 378));
        assert_eq!(track.timescale(), 23 * TICKS);
        assert_eq!(track.sample_count(), 48);
        assert_eq!(track.sequence_parameter_set()?[0] & 31, 7);
        assert_eq!(track.picture_parameter_set()?[0] & 31, 8);
        for n in 0..48 {
            let sample = movie.read_sample(1, n + 1)?.context("missing frame")?;
            assert_eq!(sample.start_time, u64::from(n * TICKS));
            assert_eq!(sample.duration, TICKS);
            assert!(!sample.bytes.is_empty());
            if n % 46 == 0 {
                assert!(sample.is_sync);
            }
        }
        Ok(())
    }
}
