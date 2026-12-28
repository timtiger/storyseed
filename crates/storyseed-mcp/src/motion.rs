//! Single-shot motion. Only the authored timeline is persisted, never sampled pixels.
mod encode;
mod foley;
mod lips;
mod performance;
use performance::{Facing, HighFive};
#[cfg(test)]
mod tests;
mod view;
use crate::{Canvas, DrawCommand, ExportFormat, FigureArgs, ServerState};
use anyhow::{ensure, Context, Result};
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::f32::consts::TAU;

pub(super) use encode::{ExportArgs, Job};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct SetArgs {
    composition_id: String,
    timeline: Option<Timeline>,
    #[serde(default)]
    clear: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct FrameArgs {
    pub(super) composition_id: String,
    pub(super) frame: u32,
    /// Optional candidate timeline for a dry run. The saved timeline is untouched.
    pub(super) timeline: Option<Timeline>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Timeline {
    /// Integer frames per second, 12–30.
    fps: u32,
    /// Total frames, at most 30 seconds. Canvas must have even sides, 320–1920, up to 1080p area.
    frames: u32,
    /// One to four people, painted back to front.
    actors: Vec<Actor>,
    /// Timed palm contact between two stationary actors.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    high_fives: Vec<HighFive>,
    /// Optional contact sounds. Uses the local media processor on video export.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    foley: Option<foley::Foley>,
    /// Optional smooth push in or pull back over the whole shot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    camera: Option<view::Camera>,
    /// Warm lamp cues in the scene, up to twelve.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    lights: Vec<view::Light>,
    /// Optional dialogue from synthesize_dialogue. Each line drives only its speaker's mouth.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) dialogue: Vec<lips::Line>,
    // Project-only precision between dialogue revisions. A manually authored
    // timeline always establishes a new set of integer frame boundaries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(skip)]
    timing: Option<lips::Timing>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Actor {
    /// Unique name within the shot.
    id: String,
    /// Horizontal center, percent of canvas width.
    x: f32,
    /// Shoe baseline from the top, percent of canvas height.
    ground: f32,
    /// Square pose frame size, percent of canvas height. Leave extra space for jumps.
    height: f32,
    /// Coat color, #RRGGBB.
    color: Option<String>,
    /// Hat and shoe trim color. Defaults to the original red.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hat: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    skin: Option<String>,
    /// Screen direction. Independent of mirror, which selects the waving hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    facing: Option<Facing>,
    #[serde(default)]
    mirror: bool,
    /// Up to 32 actions. Eye gestures can overlap body actions.
    #[serde(default)]
    actions: Vec<Action>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    /// Move on level ground to an absolute canvas x percentage. Includes the closing step.
    Walk {
        start: u32,
        end: u32,
        to: f32,
        steps: Option<u32>,
    },
    /// Rotate toward a screen direction and hold it until the next turn or walk.
    Turn {
        start: u32,
        end: u32,
        facing: Facing,
    },
    Nod {
        start: u32,
        end: u32,
    },
    Grin {
        start: u32,
        end: u32,
    },
    Worried {
        start: u32,
        end: u32,
    },
    /// Raise, wave one to eight times, then lower. Allow at least 8 frames per cycle plus 12.
    Wave {
        start: u32,
        end: u32,
        cycles: u32,
    },
    /// Crouch, spring up and land. Allow at least 12 frames.
    Jump {
        start: u32,
        end: u32,
    },
    Blink {
        start: u32,
        end: u32,
    },
    Surprise {
        start: u32,
        end: u32,
    },
}

impl Action {
    fn span(self) -> (u32, u32) {
        match self {
            Self::Walk { start, end, .. }
            | Self::Turn { start, end, .. }
            | Self::Nod { start, end }
            | Self::Grin { start, end }
            | Self::Worried { start, end }
            | Self::Wave { start, end, .. }
            | Self::Jump { start, end }
            | Self::Blink { start, end }
            | Self::Surprise { start, end } => (start, end),
        }
    }

    fn track(self) -> u8 {
        match self {
            Self::Blink { .. } | Self::Surprise { .. } => 1,
            Self::Nod { .. } => 2,
            Self::Grin { .. } | Self::Worried { .. } => 3,
            _ => 0,
        }
    }
}

impl SetArgs {
    pub(super) fn apply(self, state: &mut ServerState) -> Result<Value> {
        ensure!(
            self.timeline.is_some() != self.clear,
            "provide either timeline or clear:true"
        );
        let id = &self.composition_id;
        if let Some(timeline) = &self.timeline {
            timeline.validate(state.store.get(id)?)?;
            timeline.mouths(state.project()?)?;
        }
        state
            .project_mut()?
            .compositions
            .get_mut(id)
            .context("unknown composition")?
            .timeline = self.timeline.map(Timeline::authored);
        state.composition_info_json(id)
    }
}

impl Timeline {
    pub(crate) fn authored(mut self) -> Self {
        self.timing = None;
        self
    }

    pub(crate) fn same_cut(&self, other: &Self) -> bool {
        self.fps == other.fps && self.frames == other.frames && self.dialogue == other.dialogue
    }

    pub(crate) fn sample(&self, state: &ServerState, id: &str, frame: u32) -> Result<Vec<u8>> {
        let shot = Shot::prepared(state, id, self)?;
        let (canvas, _) = shot.render(frame, &shot.poses(frame)?)?;
        canvas.encode(ExportFormat::Png, None)
    }

    pub(crate) fn seconds(&self) -> f64 {
        f64::from(self.frames) / f64::from(self.fps)
    }

    pub(super) fn frame_count(&self) -> u32 {
        self.frames
    }

    pub(crate) fn actor_ids(&self) -> Vec<&str> {
        self.actors.iter().map(|a| a.id.as_str()).collect()
    }

    pub(super) fn validate(&self, canvas: &Canvas) -> Result<()> {
        let (w, h) = (canvas.width, canvas.height);
        ensure!(
            [w, h]
                .iter()
                .all(|n| (320..=1920).contains(n) && n % 2 == 0)
                && w * h <= 1920 * 1080,
            "video needs even sides of 320–1920px, at most 1920×1080 pixels"
        );
        ensure!(
            (12..=30).contains(&self.fps) && (1..=30 * self.fps).contains(&self.frames),
            "use 12–30 fps and 1 frame to 30 seconds"
        );
        self.check_view()?;
        if let Some(timing) = &self.timing {
            timing.validate()?;
        }
        if let Some(sounds) = &self.foley {
            sounds.validate()?;
        }
        ensure!((1..=4).contains(&self.actors.len()), "use 1–4 actors");
        ensure!(self.dialogue.len() <= 4, "use at most four dialogue clips");
        for (i, a) in self.actors.iter().enumerate() {
            ensure!(
                !a.id.trim().is_empty()
                    && a.id.len() <= 64
                    && !self.actors[..i].iter().any(|other| other.id == a.id),
                "use distinct nonempty actor ids up to 64 bytes"
            );
            for color in [&a.color, &a.hat, &a.skin].into_iter().flatten() {
                ensure!(
                    color.len() == 7
                        && color.starts_with('#')
                        && color.bytes().skip(1).all(|b| b.is_ascii_hexdigit()),
                    "{} needs color #RRGGBB",
                    a.id
                );
            }
            let jumps = a
                .actions
                .iter()
                .any(|action| matches!(action, Action::Jump { .. }));
            let half = a.height * 0.5 * h as f32 / w as f32;
            let top = a.ground - (BASE + if jumps { 0.115 } else { 0. }) * a.height;
            let bottom = a.ground + (1. - BASE + if jumps { 0.025 } else { 0. }) * a.height;
            let side_px = a.height * h as f32 / 100.;
            ensure!(side_px >= 64., "{} needs at least 64px of height", a.id);
            ensure!(
                a.x >= half && a.x + half <= 100. && top >= 0. && bottom <= 100.,
                "{} must fit inside the canvas, reduce height or move x/ground",
                a.id
            );
            ensure!(a.actions.len() <= 32, "too many actions for {}", a.id);
            for (index, action) in a.actions.iter().enumerate() {
                let (start, end) = action.span();
                ensure!(
                    start < end && end <= self.frames,
                    "{} needs 0 <= start < end <= frames",
                    a.id
                );
                match *action {
                    Action::Wave { cycles, .. } => ensure!(
                        (1..=8).contains(&cycles) && end - start >= 12 + cycles * 8,
                        "{} needs 1–8 wave cycles and at least 12 + 8 × cycles frames",
                        a.id
                    ),
                    Action::Jump { .. } => {
                        ensure!(end - start >= 12, "{} needs 12 frames to jump", a.id)
                    }
                    _ => (),
                }
                for other in &a.actions[..index] {
                    let (s, e) = other.span();
                    ensure!(
                        action.track() != other.track() || end <= s || e <= start,
                        "overlapping actions on the same track for {}",
                        a.id
                    );
                }
            }
        }
        self.validate_performance(w, h)
    }
}

// Default stand rig: ankle at 91.8, sole 4.45 units below the ankle.
const BASE: f32 = 0.9625;

fn ease(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

// Pass the shoulder at full extension so the two-link IK bend changes smoothly.
fn hand(lift: f32, swing: f32) -> [f32; 2] {
    let angle = 75. - 114. * lift;
    let bend = if angle > 0. { -10. } else { 51. } * ease(angle.abs() / 39.);
    let upper = (angle + bend).to_radians();
    let lower = (angle - bend + swing).to_radians();
    [
        58. + 14.229 * (upper.cos() + lower.cos()),
        33. + 14.229 * (upper.sin() + lower.sin()),
    ]
}

#[derive(Debug, PartialEq)]
struct Pose {
    x: f32,
    facing: f32,
    nod: f32,
    mood: f32,
    gait: f32,
    reach: [f32; 2],
    feet: [[f32; 2]; 2],
    lift: f32,
    tuck: f32,
    right: [f32; 2],
    left: [f32; 2],
    expression: &'static str,
    mouth: Option<u8>,
}

impl Actor {
    fn at(&self, frame: u32) -> Pose {
        let rest = hand(0., 0.);
        let mut pose = Pose {
            x: self.x,
            facing: self.facing.unwrap_or_default().value(),
            nod: 0.,
            mood: 0.,
            gait: 0.,
            reach: [0.; 2],
            feet: [[42., 91.8], [58., 91.8]],
            lift: 0.,
            tuck: 0.,
            right: rest,
            left: [100. - rest[0], rest[1]],
            expression: "smile",
            mouth: None,
        };
        for action in &self.actions {
            let (start, end) = action.span();
            if !(start..end).contains(&frame) {
                continue;
            }
            let t = (frame - start) as f32 / (end - start) as f32;
            match *action {
                Action::Walk { .. } | Action::Turn { .. } => (),
                Action::Nod { .. } => pose.nod = (std::f32::consts::PI * t).sin().powi(2),
                Action::Grin { .. } | Action::Worried { .. } => {
                    pose.mood = ease(t.min(1. - t) * 6.)
                        * if matches!(action, Action::Grin { .. }) {
                            1.
                        } else {
                            -1.
                        };
                }
                Action::Blink { .. } => pose.expression = "closed",
                Action::Surprise { .. } => pose.expression = "surprised",
                Action::Wave { cycles, .. } => {
                    let ramp = (12. / (end - start) as f32).clamp(0.12, 0.22);
                    let phase = ((t - ramp) / (1. - 2. * ramp)).clamp(0., 1.);
                    let swing = 24.
                        * (TAU * cycles as f32 * phase).sin()
                        * ease(phase.min(1. - phase) * 10.);
                    pose.right = hand(ease(t.min(1. - t) / ramp), swing);
                }
                Action::Jump { .. } => {
                    // Bend the knees on the ground; in flight the body follows a parabola.
                    let edge = t.min(1. - t);
                    let air = ((edge - 0.25) * 2.).clamp(0., 0.5);
                    let arc = 4. * air * (1. - air);
                    let crouch = (TAU * 2. * edge.min(0.25)).sin().powi(2);
                    pose.lift = 0.115 * arc - 0.025 * crouch;
                    pose.tuck = 5. * arc + 2.5 * crouch;
                    pose.right = hand(ease((edge - 0.08) / 0.31), 0.);
                    pose.left = [100. - pose.right[0], pose.right[1]];
                }
            }
        }
        pose
    }

    fn paint(&self, pose: &Pose, canvas: &mut Canvas) -> Result<Value> {
        let half = self.height * 0.5 * canvas.height as f32 / canvas.width as f32;
        let top = self.ground - (BASE + pose.lift) * self.height;
        let mut args: FigureArgs = serde_json::from_value(json!({
            "composition_id":canvas.id, "pose":"stand", "color":self.color,"mirror":self.mirror,
            "bounds":[(pose.x-half).max(0.),top,(pose.x+half).min(100.),(top+self.height).min(100.)],
            "skin":self.skin,
            "expression":pose.expression, "right_hand":pose.right, "left_hand":pose.left,
            "left_foot":[pose.feet[0][0],pose.feet[0][1]-pose.tuck],
            "right_foot":[pose.feet[1][0],pose.feet[1][1]-pose.tuck]
        }))?;
        args.mouth = pose.mouth;
        args.turn = pose.facing * self.orientation();
        args.nod = pose.nod;
        args.mood = pose.mood;
        args.gait = pose.gait;
        args.reach = pose.reach;
        args.hat = self.hat.clone();
        let report = args.run(canvas)?;
        ensure!(
            report["adjusted_targets"] == json!([]),
            "unreachable target for {}",
            self.id
        );
        Ok(report["anchors"].clone())
    }
}

struct Shot {
    timeline: Timeline,
    mouths: Vec<Vec<Option<u8>>>,
    background: Vec<u8>,
    width: u32,
    height: u32,
}

impl Shot {
    fn snapshot(state: &ServerState, id: &str) -> Result<Self> {
        let timeline = state
            .project()?
            .compositions
            .get(id)
            .context("unknown composition")?
            .timeline
            .as_ref()
            .context("call set_timeline first")?;
        Self::prepared(state, id, timeline)
    }
    fn prepared(state: &ServerState, id: &str, timeline: &Timeline) -> Result<Self> {
        let mut shot = Self::new(state.store.get(id)?, timeline)?;
        shot.mouths = timeline.mouths(state.project()?)?;
        Ok(shot)
    }

    fn new(canvas: &Canvas, timeline: &Timeline) -> Result<Self> {
        timeline.validate(canvas)?;
        let (width, height) = (canvas.width, canvas.height);
        let mut background = canvas.render();
        // MP4 has no alpha. Match the preview on a white matte.
        for p in background.chunks_exact_mut(4) {
            let alpha = p[3] as u32;
            if alpha < 255 {
                for c in &mut p[..3] {
                    *c = (((*c as u32) * alpha + 127) / 255 + 255 - alpha) as u8;
                }
                p[3] = 255;
            }
        }
        let mut stage = Canvas::new(width, height, 72, None)?;
        stage.layers[0].pixels = background;
        for actor in &timeline.actors {
            if !actor.walks() {
                actor.shadow(&mut stage, actor.x)?;
            }
        }
        let mut timeline = timeline.clone();
        for actor in &mut timeline.actors {
            actor.actions.sort_by_key(|a| a.span().0);
        }
        Ok(Self {
            timeline,
            mouths: Vec::new(),
            background: stage.render(),
            width,
            height,
        })
    }

    fn poses(&self, frame: u32) -> Result<Vec<Pose>> {
        ensure!(frame < self.timeline.frames, "frame outside timeline");
        let mut poses: Vec<_> = self
            .timeline
            .actors
            .iter()
            .enumerate()
            .map(|(i, actor)| {
                let mut pose = actor.at(frame);
                actor.travel(frame, self.width, self.height, &mut pose);
                if let Some(track) = self.mouths.get(i) {
                    pose.mouth = track[frame as usize];
                }
                pose
            })
            .collect();
        self.timeline
            .meet(frame, self.width, self.height, &mut poses)?;
        Ok(poses)
    }

    fn render(&self, frame: u32, poses: &[Pose]) -> Result<(Canvas, Value)> {
        let mut scratch = Canvas::new(self.width, self.height, 72, None)?;
        scratch.layers[0].pixels.copy_from_slice(&self.background);
        for (actor, pose) in self.timeline.actors.iter().zip(poses) {
            if actor.walks() {
                actor.shadow(&mut scratch, pose.x)?;
            }
        }
        self.timeline.illuminate(
            frame,
            &mut scratch.layers[0].pixels,
            self.width,
            self.height,
        );
        let mut anchors = json!({});
        for (actor, pose) in self.timeline.actors.iter().zip(poses) {
            anchors[&actor.id] = actor.paint(pose, &mut scratch)?;
        }
        self.timeline.project(
            frame,
            &mut scratch.layers[0].pixels,
            &mut anchors,
            self.width,
            self.height,
        );
        Ok((scratch, anchors))
    }
}

impl FrameArgs {
    pub(super) fn preview(&self, state: &ServerState) -> Result<(Value, Vec<u8>)> {
        let shot = if let Some(t) = &self.timeline {
            Shot::prepared(state, &self.composition_id, t)?
        } else {
            Shot::snapshot(state, &self.composition_id)?
        };
        let poses = shot.poses(self.frame)?;
        let (canvas, anchors) = shot.render(self.frame, &poses)?;
        let mouths: Value = shot
            .timeline
            .actors
            .iter()
            .zip(&poses)
            .filter_map(|(a, p)| p.mouth.map(|level| (a.id.clone(), json!(level))))
            .collect::<serde_json::Map<_, _>>()
            .into();
        let info = json!({"composition_id":self.composition_id,"frame":self.frame,"fps":shot.timeline.fps,
            "width":shot.width,"height":shot.height,"anchors":anchors,"mouths":mouths});
        Ok((info, canvas.encode(ExportFormat::Png, None)?))
    }
}
