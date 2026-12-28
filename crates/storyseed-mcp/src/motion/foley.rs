//! Short deterministic noise transients, timed from the same integer frames as the rig.
//! No sound files, network access or model needed. A missing foley block is silent.
use super::{performance::step_count, Action, Shot};
use anyhow::{ensure, Result};
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Foley {
    /// Boot crunch volume, 0 (off) to 1.
    step: f32,
    /// Double-foot landing volume, 0 to 1.
    landing: f32,
    /// High five volume, 0 to 1.
    clap: f32,
}

impl Foley {
    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            [self.step, self.landing, self.clap]
                .iter()
                .all(|v| (0.0..=1.).contains(v)),
            "foley volumes must be in 0..1"
        );
        Ok(())
    }
}

enum Impact {
    Step,
    Landing,
    Clap,
}

fn transient(out: &mut [f32], kind: Impact, mut seed: u32, gain: f32) {
    let mut low = 0.;
    let mut mid = 0.;
    let mut previous = 0.;
    for (i, sample) in out.iter_mut().take(9600).enumerate() {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = (seed as i32) as f32 / i32::MAX as f32;
        let t = i as f32 / 48000.;
        low += 0.022 * (noise - low);
        mid += 0.22 * (noise - mid);
        let attack = (t * 1200.).min(1.);
        let fade = (1. - t * 5.).max(0.);
        let value = match kind {
            Impact::Clap => {
                // Palm impact and two much softer finger impacts.
                let tail = |delay: f32| {
                    if t < delay {
                        0.
                    } else {
                        (-92. * (t - delay)).exp()
                    }
                };
                let burst = tail(0.) + 0.45 * tail(0.006) + 0.24 * tail(0.013);
                (0.47 * (noise - previous) + 0.8 * mid) * burst
            }
            Impact::Step | Impact::Landing => {
                let weight = if matches!(kind, Impact::Landing) {
                    1.65
                } else {
                    1.
                };
                let heel = low * weight * (-33. * t).exp();
                let crunch = (mid - low) * (0.28 + 0.38 * noise.abs()) * (-15. * t).exp();
                heel + crunch
            }
        };
        *sample += value * attack * fade * gain;
        previous = noise;
    }
}

impl Shot {
    pub(super) fn effects(&self) -> Option<Vec<i16>> {
        let cues = self.timeline.foley.as_ref()?;
        let sample = |frame: u32| (frame as usize * 48000).div_ceil(self.timeline.fps as usize);
        let mut mix = vec![0.; sample(self.timeline.frames)];
        let mut seed = 0u32;
        let mut add = |frame: u32, kind: Impact, gain: f32| {
            if gain > 0. && frame < self.timeline.frames {
                seed += 1;
                transient(&mut mix[sample(frame)..], kind, seed, gain);
            }
        };
        for actor in &self.timeline.actors {
            let mut x = actor.x;
            for action in &actor.actions {
                match *action {
                    Action::Walk {
                        start,
                        end,
                        to,
                        steps,
                    } => {
                        let distance =
                            (to - x) * 100. / actor.width_percent(self.width, self.height);
                        let n = step_count(distance, steps);
                        for beat in 1..=n {
                            let frame = start + (beat * (end - start)).div_ceil(n);
                            add(
                                frame,
                                Impact::Step,
                                cues.step * if beat == n { 0.72 } else { 1. },
                            );
                        }
                        x = to;
                    }
                    Action::Jump { start, end } => add(
                        start + ((end - start) * 3).div_ceil(4),
                        Impact::Landing,
                        cues.landing,
                    ),
                    _ => (),
                }
            }
        }
        for cue in &self.timeline.high_fives {
            add((cue.start + cue.end) / 2, Impact::Clap, cues.clap);
        }
        if seed == 0 {
            return None;
        }
        Some(
            mix.into_iter()
                .map(|v| (v.clamp(-0.9, 0.9) * 32767.) as i16)
                .collect(),
        )
    }
}
