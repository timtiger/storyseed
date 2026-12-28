//! Project-local cuts. The browser and stdio tools share this versioned draft.
use crate::{ProjectContext, ServerState};
use anyhow::{ensure, Context, Result};
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use uuid::Uuid;
mod captions;
pub(crate) mod dub;
pub(crate) mod sequence;
use captions::Caption;

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Clip {
    /// Linked composition from assemble_dialogue. Omit for ordinary video cuts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shot: Option<String>,
    /// Asset ID or exports/name.mp4 returned by get_media.
    source: String,
    /// Seconds from the beginning.
    #[serde(default)]
    start: f64,
    /// Exclusive end in seconds. Omit for the whole video. For a still image, use start 0 and end as duration (default 3s).
    end: Option<f64>,
}
fn unity() -> f64 {
    1.0
}
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Audio {
    source: String,
    /// Seconds to skip at the start of the audio.
    #[serde(default)]
    start: f64,
    /// Place at this second of the assembled video.
    #[serde(default)]
    delay: f64,
    /// 0 to 2, default 1.
    #[serde(default = "unity")]
    volume: f64,
}
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Edit {
    clips: Vec<Clip>,
    /// Single-track project compatibility. Omit when using tracks.
    audio: Option<Audio>,
    /// Linked speech in shot order followed by up to four independent tracks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    tracks: Vec<Audio>,
    /// Up to 24 ordered, non-overlapping captions on the finished video.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    captions: Vec<Caption>,
    /// Seconds of overlap at each cut, 0 for a hard cut or 0.1 to 2.
    #[serde(default)]
    crossfade: f64,
    /// Original soundtrack gain 0 to 2. Zero replaces it.
    #[serde(default = "unity")]
    original_volume: f64,
    /// Even [width,height] up to 1080p area, default [1280,720]. Preserve aspect with padding.
    size: Option<[u32; 2]>,
}
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Draft {
    revision: u64,
    edit: Edit,
}
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ExportEdit {
    revision: u64,
    filename: String,
}
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Convert {
    /// A video or audio asset ID, or exports/name.mp4 from get_media.
    pub(super) source: String,
    /// New MP4, WebM, MOV, MKV, WAV, FLAC, MP3 or M4A basename.
    filename: String,
}

fn ext(name: &str) -> String {
    Path::new(name)
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}
fn format(name: &str) -> Option<(&'static str, &'static str)> {
    Some(match ext(name).as_str() {
        "mp4" | "mov" | "m4v" => ("mov", "video"),
        "webm" | "mkv" => ("matroska", "video"),
        "m4a" => ("mov", "audio"),
        "mp3" => ("mp3", "audio"),
        "wav" => ("wav", "audio"),
        "flac" => ("flac", "audio"),
        "ogg" | "opus" => ("ogg", "audio"),
        "png" => ("png_pipe", "image"),
        "jpg" | "jpeg" => ("jpeg_pipe", "image"),
        "webp" => ("webp_pipe", "image"),
        _ => return None,
    })
}
fn leaf(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.contains(['/', '\\', ':'])
        && !name.chars().any(char::is_control)
}
pub(super) fn directory(p: &ProjectContext, dir: &str) -> Result<PathBuf> {
    let path = p.project_root.canonicalize()?.join(dir);
    ensure!(
        path.canonicalize()? == path && path.is_dir(),
        "invalid project media directory"
    );
    Ok(path)
}
pub(super) fn import(state: &mut ServerState, name: String, bytes: &[u8]) -> Result<Value> {
    ensure!(
        leaf(&name) && name.len() <= 180 && format(&name).is_some() && !bytes.is_empty(),
        "choose a local video, audio or image file"
    );
    state.store_asset(name, None, bytes)
}
pub(super) fn source(p: &ProjectContext, id: &str) -> Result<PathBuf> {
    let (folder, name) = if let Some(name) = id.strip_prefix("exports/") {
        ("exports", name)
    } else {
        let asset = p.assets.get(id).context("unknown media asset")?;
        (
            "assets",
            asset
                .stored_relative_path
                .strip_prefix("assets/")
                .context("invalid asset")?,
        )
    };
    ensure!(
        leaf(name) && format(name).is_some(),
        "unsupported local media source"
    );
    let path = directory(p, folder)?.join(name);
    ensure!(
        path.canonicalize()? == path && path.is_file(),
        "invalid or linked media source"
    );
    Ok(path)
}
pub(super) fn info(state: &ServerState) -> Result<Value> {
    let p = state.project()?;
    let mut sources = vec![];
    for id in &p.asset_order {
        if let Ok(path) = source(p, id) {
            let asset = &p.assets[id];
            let (_, kind) = format(&path.to_string_lossy()).unwrap();
            let mut entry = json!({"source":id,"name":asset.original_filename,"kind":kind});
            if let Some(utterance) = &asset.speech {
                entry["speech"] = json!(utterance);
            }
            sources.push(entry);
        }
    }
    // Archives may not preserve empty directories. Listing assets is read-only.
    let mut files = if p.exports_dir.try_exists()? {
        fs::read_dir(directory(p, "exports")?)?
            .flatten()
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    files.sort_by_cached_key(|item| item.metadata().and_then(|m| m.modified()).ok());
    for file in files {
        let name = file.file_name().to_string_lossy().into_owned();
        let id = format!("exports/{name}");
        if let Some((_, kind)) = format(&name) {
            if source(p, &id).is_ok() {
                sources.push(json!({"source":id,"name":name,"kind":kind}));
            }
        }
    }
    let mut canvases = vec![];
    for id in &p.composition_order {
        let meta = &p.compositions[id];
        let canvas = state.store.get(id)?;
        // Edits to a timeline can leave both canvas revision and frame count
        // unchanged. A session-local cache key avoids rerendering idle frames.
        let animation = meta
            .timeline
            .as_ref()
            .map(|t| dub::key(t, canvas.revision))
            .transpose()?;
        canvases.push(json!({"id":id,"name":meta.name,"revision":canvas.revision,
            "animation":animation,
            "dialogue":meta.timeline.as_ref().map(|t|&t.dialogue),
            "actors":meta.timeline.as_ref().map(|t|t.actor_ids()),
            "frames":meta.timeline.as_ref().map(|t|t.frame_count())}));
    }
    Ok(
        json!({"project":p.project_name,"sources":sources,"canvases":canvases,
        "processor_available":command().is_ok(), "speech":crate::speech::status(),"cast":p.cast,
        "revision":p.edit.as_ref().map_or(0,|d|d.revision),"edit":p.edit.as_ref().map(|d|&d.edit)}),
    )
}

impl Edit {
    fn audio_tracks(&self) -> impl Iterator<Item = &Audio> {
        self.audio.iter().chain(&self.tracks)
    }

    fn overlap(&self) -> u32 {
        (self.crossfade * 30.).round() as u32
    }

    fn check_length(&self, index: usize, frames: u32) -> Result<()> {
        let joins = u32::from(index > 0) + u32::from(index + 1 < self.clips.len());
        ensure!(
            frames > joins * self.overlap(),
            "clip {} is too short for the crossfade",
            index + 1
        );
        Ok(())
    }

    fn inputs(&self, p: &ProjectContext) -> Result<Vec<PathBuf>> {
        ensure!(
            (1..=12).contains(&self.clips.len()),
            "choose 1–12 video or image clips"
        );
        let [w, h] = self.size.unwrap_or([1280, 720]);
        ensure!(
            [w, h].iter().all(|v| (64..=1920).contains(v) && v % 2 == 0) && w * h <= 1920 * 1080,
            "invalid video size"
        );
        ensure!(
            (0.0..=2.0).contains(&self.original_volume),
            "invalid original volume"
        );
        let linked = self.linked_lines(p)?;
        ensure!(
            self.tracks.len() <= linked + 4 && (self.audio.is_none() || self.tracks.is_empty()),
            "use audio or up to four tracks, not both"
        );
        ensure!(
            self.crossfade == 0. || (self.clips.len() > 1 && (0.1..=2.).contains(&self.crossfade)),
            "crossfade needs two or more clips and 0.1 to 2 seconds"
        );
        let mut paths = vec![];
        let mut known_duration = Some(0.0);
        for (index, clip) in self.clips.iter().enumerate() {
            ensure!(
                (0.0..86400.).contains(&clip.start)
                    && clip
                        .end
                        .is_none_or(|end| (0.05..=300.).contains(&(end - clip.start))),
                "invalid clip interval"
            );
            let path = source(p, &clip.source)?;
            let kind = format(&path.to_string_lossy()).unwrap().1;
            match kind {
                "video" => (),
                "image" => ensure!(
                    clip.start == 0.,
                    "use start 0 and end as the image duration"
                ),
                _ => anyhow::bail!("expected a video or image clip"),
            }
            let end = clip.end.or_else(|| (kind == "image").then_some(3.));
            known_duration = if let (Some(start), Some(end)) = (known_duration, end) {
                let total = start + (end - clip.start);
                self.check_length(
                    index,
                    (total * 30.).round() as u32 - (start * 30.).round() as u32,
                )?;
                ensure!(total <= 300.001, "edit exceeds 300 seconds");
                Some(total)
            } else {
                None
            };
            paths.push(path);
        }
        let available = known_duration
            .map(|seconds| {
                (seconds * 30.).round() as u32 - self.overlap() * (self.clips.len() - 1) as u32
            })
            .unwrap_or(9000);
        captions::validate(&self.captions, available)?;
        for a in self.audio_tracks() {
            ensure!(
                (0.0..86400.).contains(&a.start)
                    && (0.0..f64::from(available) / 30.).contains(&a.delay)
                    && (0.0..=2.0).contains(&a.volume),
                "invalid audio start, delay or volume"
            );
            let path = source(p, &a.source)?;
            ensure!(
                format(&path.to_string_lossy()).unwrap().1 != "image",
                "an image has no audio"
            );
            paths.push(path);
        }
        Ok(paths)
    }
}
impl Draft {
    pub(super) fn preview(mut self, state: &ServerState) -> Result<Job> {
        let p = state.project()?;
        ensure!(
            self.revision == p.edit.as_ref().map_or(0, |d| d.revision),
            "edit changed, refresh before preview"
        );
        let inputs = self.edit.inputs(p)?;
        let size = self.edit.size.unwrap_or([1280, 720]);
        let edge = size[0].max(size[1]).max(640);
        self.edit.size = Some(size.map(|x| (x * 320 / edge).max(1) * 2));
        let destination = export_dir(p)?.join(format!(".preview-{}.mp4", Uuid::new_v4()));
        Ok(Job {
            inputs,
            draft: self,
            destination,
            extension: "mp4".into(),
        })
    }

    pub(super) fn apply(mut self, state: &mut ServerState) -> Result<Value> {
        let project = state.project_mut()?;
        ensure!(
            self.revision == project.edit.as_ref().map_or(0, |d| d.revision),
            "edit changed, refresh get_media before saving"
        );
        self.edit.inputs(project)?;
        self.revision = self.revision.checked_add(1).context("invalid revision")?;
        let revision = self.revision;
        let old = project.edit.replace(self);
        if let Err(e) = state.save_current_project() {
            state.project_mut()?.edit = old;
            return Err(e);
        }
        Ok(json!({"revision":revision,"saved":true}))
    }
}
pub(super) struct Job {
    draft: Draft,
    inputs: Vec<PathBuf>,
    destination: PathBuf,
    extension: String,
}
impl ExportEdit {
    pub(super) fn prepare(self, state: &ServerState) -> Result<Job> {
        let p = state.project()?;
        let draft = p.edit.as_ref().context("call set_edit first")?;
        ensure!(
            draft.revision == self.revision,
            "edit changed, refresh get_media"
        );
        let (destination, extension) = output(p, &self.filename)?;
        Ok(Job {
            inputs: draft.edit.inputs(p)?,
            draft: draft.clone(),
            destination,
            extension,
        })
    }
}
pub(super) fn export_dir(p: &ProjectContext) -> Result<PathBuf> {
    fs::create_dir_all(&p.exports_dir)?;
    directory(p, "exports")
}

fn output(p: &ProjectContext, name: &str) -> Result<(PathBuf, String)> {
    let extension = ext(name);
    ensure!(
        leaf(name)
            && matches!(
                extension.as_str(),
                "mp4" | "webm" | "mov" | "mkv" | "wav" | "flac" | "mp3" | "m4a"
            ),
        "use a new MP4, WebM, MOV, MKV, WAV, FLAC, MP3 or M4A basename"
    );
    let destination = export_dir(p)?.join(name);
    ensure!(!destination.try_exists()?, "file exists, choose a new name");
    Ok((destination, extension))
}

pub(super) struct Conversion {
    path: PathBuf,
    destination: PathBuf,
    extension: String,
}
impl Convert {
    pub(super) fn prepare(self, state: &ServerState) -> Result<Conversion> {
        let p = state.project()?;
        let path = source(p, &self.source)?;
        let (destination, extension) = output(p, &self.filename)?;
        ensure!(
            format(&path.to_string_lossy()).unwrap().1 != "image",
            "use set_edit for still images"
        );
        Ok(Conversion {
            path,
            destination,
            extension,
        })
    }
}
fn audio_format(extension: &str) -> bool {
    matches!(extension, "wav" | "flac" | "mp3" | "m4a")
}

// Conversion is deliberately independent of the active draft. A single
// source keeps its own frame rate, variable timestamps and optional audio.
impl Conversion {
    fn run(self) -> Result<Value> {
        let meta = probe(&self.path)?;
        let audio_only = audio_format(&self.extension);
        ensure!(
            meta.duration > 0. && meta.duration <= 300.,
            "convert sources of up to 300 seconds"
        );
        ensure!(
            if audio_only {
                meta.audio
            } else {
                meta.video && format(&self.path.to_string_lossy()).unwrap().1 == "video"
            },
            "the source lacks the required stream"
        );
        let mut cmd = command()?;
        cmd.args(["-loglevel", "error", "-xerror"]);
        input(&mut cmd, &self.path);
        if !audio_only {
            cmd.args([
                "-map",
                "0:v:0",
                "-vf",
                "pad=ceil(iw/2)*2:ceil(ih/2)*2,format=yuv420p",
                "-fps_mode",
                "passthrough",
            ]);
        }
        if meta.audio {
            cmd.args(["-map", "0:a:0"]);
        }
        cmd.args(["-map_metadata", "-1", "-t", "300"]);
        let bytes = encode(
            cmd,
            &self.destination,
            &self.extension,
            false,
            meta.audio,
            meta.duration,
        )?;
        Ok(
            json!({"path":self.destination,"bytes":bytes,"format":self.extension,"seconds":meta.duration}),
        )
    }
}

pub(super) async fn convert(job: Result<Conversion>) -> Result<Value> {
    let job = job?;
    let permit = RENDERS
        .try_acquire()
        .context("two renders already running")?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        job.run()
    })
    .await?
}
static RENDERS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);

pub(super) async fn export(job: Result<Job>) -> Result<Value> {
    let job = job?;
    let permit = RENDERS
        .try_acquire()
        .context("two renders already running")?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        job.render(false)
    })
    .await?
}

pub(super) async fn preview(job: Result<Job>) -> Result<Vec<u8>> {
    let job = job?;
    let permit = RENDERS
        .try_acquire()
        .context("two renders already running")?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        job.render(true)?;
        let preview = fs::read(&job.destination);
        let _ = fs::remove_file(&job.destination);
        Ok(preview?)
    })
    .await?
}

fn command() -> Result<Command> {
    let exe=std::env::var_os("STORYSEED_FFMPEG").map(PathBuf::from)
        .context("media processor missing: install StorySeed with dependencies or set STORYSEED_FFMPEG to an absolute ffmpeg binary")?;
    ensure!(
        exe.is_absolute() && exe.is_file(),
        "invalid STORYSEED_FFMPEG path"
    );
    let mut cmd = Command::new(exe);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .args(["-nostdin", "-hide_banner", "-n"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    Ok(cmd)
}

// Only StorySeed's own freshly encoded H.264 and mono signed PCM enter this path.
pub(crate) fn attach_effects(video: &Path, pcm: &Path, output: &Path) -> Result<()> {
    let mut cmd = command()?;
    cmd.args(["-v", "error", "-xerror"]);
    input(&mut cmd, video);
    cmd.args([
        "-protocol_whitelist",
        "file",
        "-f",
        "s16le",
        "-ar",
        "48000",
        "-ac",
        "1",
        "-i",
    ])
    .arg(pcm)
    .args([
        "-map",
        "0:v:0",
        "-map",
        "1:a:0",
        "-c:v",
        "copy",
        "-c:a",
        "aac",
        "-b:a",
        "128k",
        "-map_metadata",
        "-1",
        "-movflags",
        "+faststart",
    ])
    .arg(output);
    let (success, message) = execute(&mut cmd, Duration::from_secs(60))?;
    ensure!(success, "cannot add contact sounds: {message}");
    Ok(())
}

// Drain diagnostics continuously, but bound what a malformed input can
// retain in memory. A hung process must not occupy a render slot forever.
fn execute(cmd: &mut Command, timeout: Duration) -> Result<(bool, String)> {
    let mut child = cmd.spawn()?;
    let mut stderr = child.stderr.take().context("missing diagnostics pipe")?;
    let start = Instant::now();
    std::thread::scope(|scope| {
        let logs = scope.spawn(move || -> io::Result<Vec<u8>> {
            let mut bytes = vec![];
            stderr.by_ref().take(128 * 1024).read_to_end(&mut bytes)?;
            io::copy(&mut stderr, &mut io::sink())?;
            Ok(bytes)
        });
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if start.elapsed() > timeout {
                let _ = child.kill();
                let _ = child.wait();
                anyhow::bail!("media operation timed out");
            }
            std::thread::sleep(Duration::from_millis(15));
        };
        let bytes = logs
            .join()
            .map_err(|_| anyhow::anyhow!("media diagnostic reader failed"))??;
        Ok((
            status.success(),
            String::from_utf8_lossy(&bytes).into_owned(),
        ))
    })
}
// Only file inputs using a known demuxer. No playlists, user filters or shell.
fn input(cmd: &mut Command, path: &Path) {
    cmd.args([
        "-protocol_whitelist",
        "file",
        "-f",
        format(&path.to_string_lossy()).unwrap().0,
        "-i",
    ])
    .arg(path);
}

struct Probe {
    duration: f64,
    audio: bool,
    video: bool,
}
fn probe(path: &Path) -> Result<Probe> {
    let mut cmd = command()?;
    input(&mut cmd, path);
    // ffmpeg without an output prints the input description and exits nonzero.
    let (_, log) = execute(&mut cmd, Duration::from_secs(15))?;
    let duration = log
        .lines()
        .find_map(|line| {
            let value = line.trim().strip_prefix("Duration: ")?.split(',').next()?;
            let mut parts = value.split(':');
            Some(
                parts.next()?.parse::<f64>().ok()? * 3600.
                    + parts.next()?.parse::<f64>().ok()? * 60.
                    + parts.next()?.parse::<f64>().ok()?,
            )
        })
        .context("cannot read media duration, use a finalized local file")?;
    let stream = |kind: &str| {
        log.lines()
            .any(|l| l.trim().starts_with("Stream #0:") && l.contains(kind))
    };
    Ok(Probe {
        duration,
        audio: stream("Audio: "),
        video: stream("Video: "),
    })
}

impl Job {
    fn render(&self, preview: bool) -> Result<Value> {
        let edit = &self.draft.edit;
        let [width, height] = edit.size.unwrap_or([1280, 720]);
        let mut cmd = command()?;
        cmd.args([
            "-loglevel",
            "error",
            "-xerror",
            "-filter_complex_threads",
            "2",
        ]);
        let sound_only = audio_format(&self.extension);
        let mut filters = vec![];
        let mut order = String::new();
        let mut requested = 0.;
        let mut source_frames = 0;
        let mut frames = 0_u32;
        let overlap = edit.overlap();
        let mut video = String::from("[v0]");
        let mut base = String::from("[a0]");
        let mut audible = false;
        let stereo = "aformat=sample_rates=48000:channel_layouts=stereo";
        for (i, c) in edit.clips.iter().enumerate() {
            let path = &self.inputs[i];
            let still = format(&path.to_string_lossy()).unwrap().1 == "image";
            let meta = if still {
                Probe {
                    duration: c.end.unwrap_or(3.),
                    audio: false,
                    video: true,
                }
            } else {
                probe(path)?
            };
            let end = c.end.unwrap_or(meta.duration);
            ensure!(
                meta.video && end <= meta.duration + 0.005 && end - c.start >= 0.05,
                "clip {} is outside the video",
                i + 1
            );
            requested += end - c.start;
            ensure!(requested <= 300.001, "edit exceeds 300 seconds");
            // Round cumulative cuts, not individual lengths. 48 kHz / 30 fps
            // gives exactly 1600 samples per frame, even across silent clips.
            let next = (requested * 30.).round() as u32;
            let count = next - source_frames;
            source_frames = next;
            edit.check_length(i, count)?;
            let samples = count * 1600;
            if still {
                cmd.args(["-framerate", "30"]);
            } else {
                cmd.arg("-ss")
                    .arg(format!("{:.6}", c.start))
                    .arg("-t")
                    .arg(format!("{:.6}", end - c.start));
            }
            input(&mut cmd, path);
            if !sound_only {
                filters.push(format!("[{i}:v:0]setpts=PTS-STARTPTS,scale={width}:{height}:force_original_aspect_ratio=decrease:force_divisible_by=2,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2,setsar=1,fps=30,format=yuv420p,tpad=stop_mode=clone:stop={count},trim=end_frame={count}[v{i}]"));
                order.push_str(&format!("[v{i}]"));
            }
            let audio = if meta.audio && edit.original_volume > 0. {
                audible = true;
                format!(
                    "[{i}:a:0]asetpts=PTS-STARTPTS,{stereo},volume={},apad",
                    edit.original_volume
                )
            } else {
                "anullsrc=r=48000:cl=stereo".into()
            };
            filters.push(format!("{audio},atrim=end_sample={samples}[a{i}]"));
            order.push_str(&format!("[a{i}]"));
            if overlap > 0 && i > 0 {
                // Both transitions use the same cut expressed in frames and samples.
                let offset = f64::from(frames - overlap) / 30.;
                let seconds = f64::from(overlap) / 30.;
                if !sound_only {
                    filters.push(format!("{video}[v{i}]xfade=transition=fade:duration={seconds:.6}:offset={offset:.6}[vx{i}]"));
                    video = format!("[vx{i}]");
                }
                filters.push(format!(
                    "{base}[a{i}]acrossfade=ns={}[ax{i}]",
                    overlap * 1600
                ));
                base = format!("[ax{i}]");
            }
            frames = next - (i as u32) * overlap;
        }
        captions::validate(&edit.captions, frames)?;
        let duration = f64::from(frames) / 30.;
        let n = edit.clips.len();
        if overlap == 0 {
            video = if sound_only { "" } else { "[outv]" }.into();
            base = "[base]".into();
            filters.push(format!(
                "{order}concat=n={n}:v={}:a=1{video}{base}",
                u8::from(!sound_only)
            ));
        }
        let mut mix = base.clone();
        let mut next_input = n;
        for a in edit.audio_tracks() {
            let j = next_input;
            next_input += 1;
            let path = &self.inputs[j];
            let meta = probe(path)?;
            ensure!(
                meta.audio && a.start < meta.duration && a.delay < duration,
                "audio missing or outside edit"
            );
            cmd.arg("-ss")
                .arg(format!("{:.6}", a.start))
                .arg("-t")
                .arg(format!("{duration:.6}"));
            input(&mut cmd, path);
            let delay = (a.delay * 48000.).round() as u64;
            filters.push(format!(
                "[{j}:a:0]asetpts=PTS-STARTPTS,{stereo},volume={},adelay={delay}S:all=1[add{j}]",
                a.volume
            ));
            mix.push_str(&format!("[add{j}]"));
            audible |= a.volume > 0.;
        }
        if next_input > n {
            filters.push(format!(
                "{mix}amix=inputs={}:duration=first:normalize=0[mix]",
                next_input - n + 1
            ));
            base = "[mix]".into();
        }
        ensure!(!sound_only || audible, "no audible track to extract");
        let mut plates = captions::Plates::default();
        if !sound_only {
            if overlap > 0 {
                filters.push(format!("{video}format=yuv420p[transitioned]"));
                video = "[transitioned]".into();
            }
            for (i, cue) in edit.captions.iter().enumerate() {
                let (start, end) = cue.frames();
                if preview && start >= 900 {
                    break;
                }
                let path = plates.write(&self.destination, cue, width, height)?;
                input(&mut cmd, path);
                filters.push(format!("{video}[{next_input}:v:0]overlay=x=(W-w)/2:y=H-h-H*0.055:enable='between(n,{start},{})'[sub{i}]", end - 1));
                video = format!("[sub{i}]");
                next_input += 1;
            }
        }
        cmd.arg("-filter_complex").arg(filters.join(";"));
        if !sound_only {
            cmd.args(["-map", &video]);
        }
        let limit = if preview { duration.min(30.) } else { duration };
        cmd.args(["-map", &base, "-map_metadata", "-1", "-t"])
            .arg(format!("{limit:.6}"));
        if preview {
            cmd.args(["-maxrate", "2M", "-bufsize", "4M"]);
        }
        let bytes = encode(
            cmd,
            &self.destination,
            &self.extension,
            preview,
            true,
            limit,
        )?;
        Ok(
            json!({"path":self.destination,"revision":self.draft.revision,"seconds":duration,"bytes":bytes,"format":self.extension,"frames":if sound_only {None}else{Some(frames)}}),
        )
    }
}

fn encode(
    mut cmd: Command,
    destination: &Path,
    extension: &str,
    preview: bool,
    expect_audio: bool,
    limit: f64,
) -> Result<u64> {
    if extension == "mp4" {
        cmd.args(["-movflags", "+faststart"]);
    }
    match extension {
        "mp3" => cmd.args(["-c:a", "libmp3lame", "-q:a", "3"]),
        "flac" => cmd.args(["-c:a", "flac"]),
        "wav" => cmd.args(["-c:a", "pcm_s16le"]),
        "m4a" => cmd.args(["-c:a", "aac"]),
        "webm" => cmd.args([
            "-c:v",
            "libvpx-vp9",
            "-deadline",
            "realtime",
            "-cpu-used",
            "5",
            "-crf",
            "28",
            "-b:v",
            "0",
            "-c:a",
            "libopus",
        ]),
        _ => cmd.args([
            "-c:v", "libx264", "-preset", "veryfast", "-crf", "19", "-c:a", "aac",
        ]),
    };
    let tmp = destination.with_file_name(format!(".edit-{}.{extension}", Uuid::new_v4()));
    let result = (|| -> Result<u64> {
        let (success, log) = execute(
            cmd.arg(&tmp),
            Duration::from_secs(if preview { 90 } else { 900 }),
        )?;
        ensure!(
            success,
            "media export failed: {}",
            log.chars().take(600).collect::<String>()
        );
        let bytes = fs::metadata(&tmp)?.len();
        ensure!(bytes > 0, "empty media output");
        ensure!(!preview || bytes <= 16 * 1024 * 1024, "preview too large");
        let result = probe(&tmp)?;
        ensure!(
            (audio_format(extension) || result.video)
                && (!expect_audio || result.audio)
                && (result.duration - limit).abs() < 0.1,
            "incomplete output, check your clip boundaries"
        );
        fs::hard_link(&tmp, destination)
            .context("cannot publish, check file name and hard link support")?;
        Ok(bytes)
    })();
    let _ = fs::remove_file(tmp);
    result
}
