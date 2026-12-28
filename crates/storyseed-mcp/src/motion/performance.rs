//! Sample in actor-local units, keeping planted ankles and shared contacts in world space.
use super::*;

#[derive(Default, Debug, Copy, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(super) enum Facing {
    Left,
    #[default]
    Front,
    Right,
}
impl Facing {
    pub(super) fn value(self) -> f32 {
        match self {
            Self::Left => -1.,
            Self::Front => 0.,
            Self::Right => 1.,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct HighFive {
    actors: [String; 2],
    pub(super) start: u32,
    pub(super) end: u32,
}

struct Palm {
    actor: usize,
    side: usize,
    target: [f32; 2],
}

pub(super) fn step_count(distance: f32, steps: Option<u32>) -> u32 {
    steps.unwrap_or_else(|| (distance.abs() / 20.).ceil() as u32 + 1)
}

impl Actor {
    pub(super) fn width_percent(&self, w: u32, h: u32) -> f32 {
        self.height * h as f32 / w as f32
    }

    pub(super) fn orientation(&self) -> f32 {
        if self.mirror {
            -1.
        } else {
            1.
        }
    }

    pub(super) fn walks(&self) -> bool {
        self.actions
            .iter()
            .any(|a| matches!(a, Action::Walk { .. }))
    }

    pub(super) fn shadow(&self, canvas: &mut Canvas, x: f32) -> Result<()> {
        let size = self.height * canvas.height as f32 / 100.;
        canvas.apply_group(&[DrawCommand::Ellipse {
            cx: x * canvas.width as f32 / 100.,
            cy: self.ground * canvas.height as f32 / 100.,
            rx: size * 0.20,
            ry: size * 0.024,
            fill: Some("#522642".into()),
            stroke: None,
            stroke_width: 1.,
            opacity: 0.22,
        }])?;
        Ok(())
    }

    fn check_travel(&self, side: f32, fps: u32) -> Result<()> {
        let mut x = self.x;
        let mut actions = self.actions.clone();
        actions.sort_by_key(|a| a.span().0);
        for a in actions {
            let (start, end) = a.span();
            let duration = end - start;
            match a {
                Action::Walk { to, steps, .. } => {
                    ensure!(
                        to >= side * 0.5 && to + side * 0.5 <= 100. && to != x,
                        "{} needs a different walk target inside the canvas",
                        self.id
                    );
                    ensure!(
                        self.ground + 0.10 * self.height <= 100.,
                        "{} needs space below the feet",
                        self.id
                    );
                    let distance = (to - x) * 100. / side;
                    let count = step_count(distance, steps);
                    ensure!(
                        (2..=64).contains(&count) && distance.abs() <= 20. * (count-1) as f32 + 0.0001,
                        "{} needs 2–64 steps including the closing step, stride at most 20% of height",
                        self.id
                    );
                    let min_frames = count * (fps * 22).div_ceil(100).max(4);
                    ensure!(
                        duration >= min_frames,
                        "{} needs at least {min_frames} frames to walk {count} steps",
                        self.id
                    );
                    x = to;
                }
                Action::Turn { .. } | Action::Nod { .. } => {
                    ensure!(duration >= 6, "{} needs 6 frames to turn or nod", self.id)
                }
                Action::Grin { .. } | Action::Worried { .. } => ensure!(
                    duration >= 3,
                    "{} needs 3 frames for an expression",
                    self.id
                ),
                _ => (),
            }
        }
        Ok(())
    }

    // Shot::new sorts a private copy. Sampling never depends on the previous frame.
    pub(super) fn travel(&self, frame: u32, w: u32, h: u32, pose: &mut Pose) {
        for action in &self.actions {
            let (start, end) = action.span();
            if frame < start {
                break;
            }
            let elapsed = (frame - start) as f32;
            let duration = (end - start) as f32;
            match *action {
                Action::Turn { facing, .. } => {
                    pose.facing += (facing.value() - pose.facing) * ease(elapsed / duration);
                }
                Action::Walk { to, steps, .. } => {
                    let delta = to - pose.x;
                    pose.facing +=
                        (delta.signum() - pose.facing) * ease(elapsed / (duration * 0.25).min(6.));
                    if frame >= end {
                        pose.x = to;
                        continue;
                    }
                    let side = self.width_percent(w, h);
                    let distance = delta * 100. / side;
                    let n = step_count(distance, steps);
                    // Every footfall is an integer frame, including when n doesn't divide duration.
                    let k = (frame - start) * n / (end - start);
                    let beat = |i: u32| (i * (end - start)).div_ceil(n);
                    let t = (frame - start - beat(k)) as f32 / (beat(k + 1) - beat(k)) as f32;
                    let advance = pose.step(k, n, t, distance * self.orientation());
                    pose.x += advance * side * self.orientation() / 100.;
                }
                _ => (),
            }
        }
    }
}

impl Pose {
    fn step(&mut self, k: u32, n: u32, t: f32, distance: f32) -> f32 {
        let stride = distance / (n - 1) as f32;
        let beat = k as f32 + t;
        let center = if k == 0 {
            0.5 * t * t
        } else if k == n - 1 {
            (n - 1) as f32 - 0.5 * (1. - t).powi(2)
        } else {
            beat - 0.5
        };
        self.gait = ease(beat.min(n as f32 - beat) * 2.);
        let swing = usize::from(stride > 0.) ^ (k as usize % 2);
        let mut drop = 0.;
        for (i, foot) in self.feet.iter_mut().enumerate() {
            // Narrow the stance in mid-stride. Keeping both feet eight units
            // off center would put them on top of each other every other step.
            let sign = if i == 0 { -1. } else { 1. };
            let landing = |beat: u32| {
                let spread = if beat == 0 || beat >= n - 1 || stride.abs() <= 8. {
                    8. * sign
                } else if n % 2 == 1 && beat == n - 2 {
                    // Leave room for the last foot to land in the rest pose.
                    -(stride.abs() - 8.).min(4.) * stride.signum()
                } else {
                    0.
                };
                beat as f32 * stride + spread
            };
            let mut contact = landing(k);
            if i == swing {
                let from = landing(k.saturating_sub(1));
                let to = landing((k + 1).min(n - 1));
                contact = from + (to - from) * ease(t);
                foot[1] -= stride.abs().min(6.) * (std::f32::consts::PI * t).sin().powi(2);
            }
            foot[0] = 50. + contact - center * stride;
            let offset = foot[0] - 50. - sign * 8.;
            // Lower the hips just enough to keep both two-link legs within reach.
            let hip = FigureArgs::hip_offset(self.gait);
            let limit = (35.97_f32.powi(2) - (foot[0] - 50. - sign * hip).powi(2)).sqrt();
            drop = f32::max(drop, foot[1] - 56. - limit);
            let hand = if i == 0 {
                &mut self.left
            } else {
                &mut self.right
            };
            let shoulder = 50. + sign * 8.;
            let radius = (hand[0] - shoulder).hypot(hand[1] - 33.);
            let dx = hand[0] - shoulder - offset * 0.55;
            *hand = [shoulder + dx, 33. + (radius * radius - dx * dx).sqrt()];
        }
        self.lift = -drop / 100.;
        for foot in &mut self.feet {
            foot[1] -= drop;
        }
        center * stride
    }
}

impl Timeline {
    pub(super) fn validate_performance(&self, w: u32, h: u32) -> Result<()> {
        for a in &self.actors {
            a.check_travel(a.width_percent(w, h), self.fps)?;
        }
        ensure!(
            self.high_fives.len() <= 12,
            "at most 12 high fives per shot"
        );
        for (i, cue) in self.high_fives.iter().enumerate() {
            ensure!(
                cue.end <= self.frames && cue.end.saturating_sub(cue.start) >= 12,
                "high five needs 12 frames inside the shot"
            );
            ensure!(
                cue.actors[0] != cue.actors[1],
                "high five needs two different actors"
            );
            for other in &self.high_fives[..i] {
                ensure!(
                    other.end <= cue.start
                        || cue.end <= other.start
                        || !other.actors.iter().any(|id| cue.actors.contains(id)),
                    "overlapping high fives"
                );
            }
            self.palms(cue, w, h)?;
        }
        Ok(())
    }

    fn palms(&self, cue: &HighFive, w: u32, h: u32) -> Result<[Palm; 2]> {
        let participant = |id: &str| -> Result<_> {
            let idx = self
                .actors
                .iter()
                .position(|a| a.id == id)
                .context("unknown high five actor")?;
            let a = &self.actors[idx];
            ensure!(
                a.actions.iter().all(|action| {
                    let (s, e) = action.span();
                    action.track() != 0 || e <= cue.start || s >= cue.end
                }),
                "{} needs both feet still during the high five",
                id
            );
            let x = a
                .actions
                .iter()
                .filter_map(|action| match *action {
                    Action::Walk { end, to, .. } if end <= cue.start => Some((end, to)),
                    _ => None,
                })
                .max_by_key(|(end, _)| *end)
                .map_or(a.x, |(_, to)| to);
            Ok((
                idx,
                x,
                a.width_percent(w, h),
                a.ground - (BASE - 0.33) * a.height,
            ))
        };
        let a = participant(&cue.actors[0])?;
        let b = participant(&cue.actors[1])?;
        let x = a.1 + (b.1 - a.1) * a.2 / (a.2 + b.2);
        let y = a.3.min(b.3) - 0.09 * self.actors[a.0].height.min(self.actors[b.0].height);
        let target = |(actor, cx, width, shoulder): (usize, f32, f32, f32)| -> Result<_> {
            let person = &self.actors[actor];
            let dx = (x - cx) / width * 100. * person.orientation();
            let dy = (y - shoulder) / person.height * 100.;
            ensure!(
                dx.abs() >= 19. && (dx.abs() - 8.).hypot(dy) <= 28.43,
                "{} cannot reach the high five, adjust separation or ground",
                person.id
            );
            Ok(Palm {
                actor,
                side: usize::from(dx > 0.),
                target: [50. + dx, 33. + dy],
            })
        };
        Ok([target(a)?, target(b)?])
    }

    pub(super) fn meet(&self, frame: u32, w: u32, h: u32, poses: &mut [Pose]) -> Result<()> {
        for cue in &self.high_fives {
            if !(cue.start..cue.end).contains(&frame) {
                continue;
            }
            let t = (frame - cue.start) as f32 / (cue.end - cue.start) as f32;
            let progress = ease(t.min(1. - t) / 0.44);
            if progress == 0. {
                continue;
            }
            for palm in self.palms(cue, w, h)? {
                let pose = &mut poses[palm.actor];
                let hand = if palm.side == 0 {
                    &mut pose.left
                } else {
                    &mut pose.right
                };
                // Quadratic arc through a control point directly below contact.
                // Its convex hull stays inside reach and on this actor's side.
                let control = [palm.target[0], 40.];
                let u = 1. - progress;
                *hand = std::array::from_fn(|i| {
                    u * u * hand[i]
                        + 2. * u * progress * control[i]
                        + progress * progress * palm.target[i]
                });
                pose.reach[palm.side] = progress;
            }
        }
        Ok(())
    }
}
