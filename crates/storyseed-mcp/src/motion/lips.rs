//! Audio envelopes sampled against absolute shot time. No model or decoder
//! is needed to seek an existing dialogue clip.
use super::Timeline;
use crate::{media, speech, ProjectContext};
use anyhow::{ensure, Context, Result};
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Line {
    /// Actor ID in this shot.
    pub(crate) character: String,
    /// Project WAV asset ID from synthesize_dialogue.
    pub(crate) source: String,
    /// Same offset in seconds as the audio track.
    pub(crate) delay: f64,
}

/// Unrounded frame positions, in the same traversal order as retime().
/// Only the project needs these, and only after a non-integral edit.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Timing {
    boundaries: Vec<f64>,
    fades: Vec<u32>,
}

impl Timing {
    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            self.boundaries.len() <= 2 * (4 * 32 + 12 + 12)
                && self.boundaries.iter().all(|n| (0.0..=900.).contains(n))
                && self.fades.len() <= 12
                && self.fades.iter().all(|&n| n <= 450),
            "invalid timing metadata"
        );
        Ok(())
    }
}

impl Timeline {
    // Transform action boundaries once, in shot time. Keep holds before the
    // edited line, stretch actions inside it and translate later gestures.
    pub(crate) fn retime(&mut self, start: f64, old: f64, new: f64) -> Result<()> {
        let fps = self.fps as f64;
        let first = (start * fps).round();
        let last = ((start + old) * fps).round();
        let after = ((start + new) * fps).round();
        let shift = |f: f64| {
            if f <= first {
                f
            } else if f >= last {
                f + after - last
            } else {
                first + (f - first) * (after - first) / (last - first)
            }
        };
        self.frames = shift(self.frames.into()) as u32;
        let previous = self.timing.take().unwrap_or_default();
        let mut positions = previous.boundaries.into_iter();
        let mut timing = Timing::default();
        let mut needed = false;
        let mut boundary = |frame: &mut u32| {
            let f = positions
                .next()
                .filter(|n| n.round() as u32 == *frame)
                .unwrap_or_else(|| f64::from(*frame));
            let exact = shift(f);
            *frame = exact.round() as u32;
            needed |= (exact - f64::from(*frame)).abs() > 1e-9;
            timing.boundaries.push(exact);
        };
        for contact in &mut self.high_fives {
            boundary(&mut contact.start);
            boundary(&mut contact.end);
        }
        for (i, light) in self.lights.iter_mut().enumerate() {
            boundary(&mut light.start);
            boundary(&mut light.end);
            let fade = previous.fades.get(i).copied().unwrap_or(light.fade);
            timing.fades.push(fade);
            light.fade = fade.min(light.end.saturating_sub(light.start) / 2);
        }
        for actor in &mut self.actors {
            for action in &mut actor.actions {
                use super::Action::*;
                let (a, b) = match action {
                    Jump { start, end }
                    | Walk { start, end, .. }
                    | Turn { start, end, .. }
                    | Nod { start, end }
                    | Grin { start, end }
                    | Worried { start, end }
                    | Blink { start, end }
                    | Surprise { start, end }
                    | Wave { start, end, .. } => (start, end),
                };
                boundary(a);
                boundary(b);
            }
        }
        needed |= self
            .lights
            .iter()
            .zip(&timing.fades)
            .any(|(l, &f)| l.fade != f);
        self.timing = needed.then_some(timing);
        ensure!(self.frames <= self.fps * 30, "改稿后超过 30 秒，请缩短台词");
        Ok(())
    }

    pub(super) fn mouths(&self, project: &ProjectContext) -> Result<Vec<Vec<Option<u8>>>> {
        if self.dialogue.is_empty() {
            return Ok(Vec::new());
        }
        let mut tracks = vec![vec![None; self.frames as usize]; self.actors.len()];
        let fps = self.fps as f64;
        let mut spans = Vec::new();
        for line in &self.dialogue {
            let actor = self
                .actors
                .iter()
                .position(|a| a.id == line.character)
                .context("dialogue must name an actor in the shot")?;
            ensure!(
                (0.0..self.frames as f64 / fps).contains(&line.delay),
                "invalid speech delay"
            );
            ensure!(
                project.assets.contains_key(&line.source) && !line.source.starts_with("exports/"),
                "speech needs a WAV asset ID"
            );
            let path = media::source(project, &line.source)?;
            ensure!(
                fs::metadata(&path)?.len() <= 2_880_044,
                "speech WAV too large"
            );
            let wav = fs::read(path)?;
            let end = line.delay + speech::duration(&wav)?;
            ensure!(
                end <= self.frames as f64 / fps + 1e-8,
                "speech extends past the shot"
            );
            ensure!(
                spans
                    .iter()
                    .all(|&(i, a, b)| actor != i || line.delay >= b || end <= a),
                "overlapping dialogue for {}",
                line.character
            );
            spans.push((actor, line.delay, end));
            let first = (line.delay * fps).round() as usize;
            let last = (end * fps).round() as usize;
            let rate = u32::from_le_bytes(wav[24..28].try_into().unwrap());
            let levels = envelope(&wav[44..], rate, self.fps, line.delay, first..last);
            for (slot, level) in tracks[actor][first..last].iter_mut().zip(levels) {
                *slot = Some(level);
            }
        }
        Ok(tracks)
    }
}

// RMS over each frame, normalized to the speaker's loud syllables. A quiet
// floor suppresses low-level hiss; a short symmetric filter softens jaw motion
// without accumulating lag when seeking or changing the frame rate.
fn envelope(
    pcm: &[u8],
    rate: u32,
    fps: u32,
    delay: f64,
    frames: std::ops::Range<usize>,
) -> Vec<u8> {
    let sample = |f: usize| {
        let n = ((f as f64 / fps as f64 - delay) * rate as f64).round() as usize;
        n.min(pcm.len() / 2) * 2
    };
    let energy: Vec<f32> = frames
        .map(|frame| {
            let data = &pcm[sample(frame)..sample(frame + 1)];
            let sum = data
                .chunks_exact(2)
                .map(|b| {
                    let s = i16::from_le_bytes([b[0], b[1]]) as f64;
                    s * s
                })
                .sum::<f64>();
            (sum / (data.len() / 2).max(1) as f64).sqrt() as f32
        })
        .collect();
    let mut sorted = energy.clone();
    sorted.sort_unstable_by(f32::total_cmp);
    let reference = sorted[sorted.len() * 9 / 10].max(200.);
    let floor = (reference * 0.045).max(36.);
    let amplitude = |i: usize| {
        let rms = energy.get(i).copied().unwrap_or(0.);
        ((rms - floor) / (reference - floor)).clamp(0., 1.).sqrt()
    };
    (0..energy.len())
        .map(|i| {
            if energy[i] <= floor {
                return 0;
            }
            let level =
                0.16 * amplitude(i.wrapping_sub(1)) + 0.68 * amplitude(i) + 0.16 * amplitude(i + 1);
            (level * 8.).round() as u8
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measured_at_absolute_frame_times() {
        for fps in [12, 24, 30] {
            for rate in [8000, 22050, 24000, 48000] {
                let pcm: Vec<_> = (0..rate)
                    .flat_map(|i| {
                        let sample: i16 = match i * 4 / rate {
                            1 => 1300,
                            2 => 12000,
                            _ => 20,
                        };
                        sample.to_le_bytes()
                    })
                    .collect();
                let offset = fps as usize * 23;
                let levels = envelope(&pcm, rate, fps, 23., offset..offset + fps as usize);
                let middle = levels.len() / 2;
                assert_eq!(levels[0], 0);
                assert_eq!(levels.last(), Some(&0));
                assert!((1..=5).contains(&levels[middle - 2]));
                assert_eq!(levels[middle + 1], 8);
                assert!(levels.iter().all(|&v| v <= 8));
            }
        }
    }

    #[test]
    fn silence_never_opens_the_mouth() {
        assert_eq!(envelope(&[0; 16000], 8000, 24, 0.35, 8..32), vec![0; 24]);
    }
}
