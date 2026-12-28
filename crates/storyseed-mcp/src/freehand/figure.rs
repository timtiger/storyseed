//! A figure is a plan of ordinary freehand strokes. Pose coordinates stay in
//! a square frame so that changing a hand never resizes the rest of the body.
mod person;
mod pet;
mod rig;
#[cfg(test)]
mod tests;
use super::{Brush, Curve, CurvesArgs, Light, Stroke, Units};
use anyhow::{ensure, Result};
use rig::{Bone, Part};
use rmcp::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use storyseed_core::Canvas;

type Pt = [f32; 2];
const INK: &str = "#292637";
const PAPER: &str = "#FFE0AC";

#[derive(Debug, Default, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Subject {
    #[default]
    #[serde(alias = "人", alias = "人物")]
    Person,
    #[serde(alias = "猫")]
    Cat,
    #[serde(alias = "狐狸")]
    Fox,
    #[serde(alias = "自定义")]
    Custom,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Pose {
    #[serde(alias = "站立")]
    Stand,
    #[serde(alias = "挥手")]
    Wave,
    #[serde(alias = "迈步")]
    Stride,
    #[serde(alias = "跳跃")]
    Jump,
    #[serde(alias = "坐")]
    Sit,
}

#[derive(Debug, Default, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Style {
    #[default]
    Illustration,
    Skeleton,
}

#[derive(Debug, Default, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Fit {
    #[default]
    Frame,
    Content,
}

#[derive(Debug, Default, Deserialize, serde::Serialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Expression {
    #[default]
    #[serde(alias = "微笑")]
    Smile,
    #[serde(alias = "闭眼")]
    Closed,
    #[serde(alias = "惊讶")]
    Surprised,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct FigureArgs {
    pub composition_id: String,
    /// Default person. Cat and fox sit. For other shapes use custom with joints and bones.
    #[serde(default)]
    subject: Subject,
    /// Defaults to stand for people and sit for pets.
    pose: Option<Pose>,
    /// A percent rectangle [left,top,right,bottom] on the page. Defaults to the whole page.
    bounds: Option<[f32; 4]>,
    /// frame keeps the same scale across poses. content fits joints and artwork including props.
    #[serde(default)]
    fit: Fit,
    /// Mirror the finished pose horizontally within bounds.
    #[serde(default)]
    mirror: bool,
    /// Draw the illustration (default) or a skeleton guide.
    #[serde(default)]
    style: Style,
    #[serde(default)]
    expression: Expression,
    // Derived from a shot's local audio. Static figure commands keep their original expression.
    #[serde(skip)]
    pub(crate) mouth: Option<u8>,
    // Per-frame rig controls. Static drawing commands keep the original rest pose.
    #[serde(skip)]
    pub(crate) turn: f32,
    #[serde(skip)]
    pub(crate) nod: f32,
    #[serde(skip)]
    pub(crate) mood: f32,
    #[serde(skip)]
    pub(crate) gait: f32,
    #[serde(skip)]
    pub(crate) reach: [f32; 2],
    #[serde(skip)]
    pub(crate) hat: Option<String>,
    /// Shirt or fur color, #RRGGBB.
    color: Option<String>,
    /// Person only. #RRGGBB.
    skin: Option<String>,
    /// Person only. Relative head size, 0.75 to 1.25, default 1.
    head_scale: Option<f32>,
    /// Person only. Hand target in local 0..100 square before mirroring. Left is page left.
    left_hand: Option<Pt>,
    /// Person only. As for left_hand. Unreachable targets are clamped and reported.
    right_hand: Option<Pt>,
    /// Person only. Ankle target in the same frame as left_hand.
    left_foot: Option<Pt>,
    /// Person only. Ankle target in the same frame as left_hand.
    right_foot: Option<Pt>,
    /// Custom only. Named points in the local 0..100 square.
    #[serde(default)]
    joints: BTreeMap<String, Pt>,
    /// Custom only. Ordered chains connecting named points.
    #[serde(default)]
    bones: Vec<Bone>,
    /// Attach artwork to anchors, e.g. a flag at right_hand. Works on any subject.
    #[serde(default)]
    parts: Vec<Part>,
    /// Also return editable draw_curves arguments in pixels, in paint order.
    #[serde(default)]
    return_strokes: bool,
    /// Return anchors and warnings without changing the canvas.
    #[serde(default)]
    preview_only: bool,
}

#[derive(Default)]
struct Drawing {
    strokes: Vec<Stroke>,
    joints: BTreeMap<String, Pt>,
    adjusted: Vec<String>,
}

impl Drawing {
    // Estimate the painted extent before the viewport transform. Include
    // invisible anchors so exported pixel coordinates stay on the page.
    fn extent(&self) -> Result<[Pt; 2]> {
        let mut low = [f32::INFINITY; 2];
        let mut high = [f32::NEG_INFINITY; 2];
        let mut include = |point: Pt, radius: f32| {
            for k in 0..2 {
                low[k] = low[k].min(point[k] - radius);
                high[k] = high[k].max(point[k] + radius);
            }
        };
        for &p in self.joints.values() {
            include(p, 0.);
        }
        for stroke in &self.strokes {
            let width = stroke.width.unwrap_or(0.);
            ensure!(
                (0.0..=1000.).contains(&width),
                "check part width and anchor spacing"
            );
            let radius = match stroke.brush {
                Brush::Fur => width * 1.7,
                Brush::Watercolor => width,
                _ => width * 0.5,
            };
            for &p in &stroke.points {
                include(p, radius);
            }
        }
        Ok([low, high])
    }

    fn joint(&mut self, name: impl Into<String>, p: Pt) {
        self.joints.insert(name.into(), p);
    }
    fn fill(&mut self, color: &str, points: &[Pt], sharp: &[usize]) {
        self.strokes.push(Stroke {
            brush: Brush::Fill,
            curve: Some(Curve::Natural),
            points: points.to_vec(),
            color: Some(color.into()),
            corners: sharp.to_vec(),
            ..Default::default()
        });
    }
    fn oval(&mut self, color: &str, [x, y]: Pt, rx: f32, ry: f32) {
        let points: [Pt; 12] = std::array::from_fn(|i| {
            let a = i as f32 * std::f32::consts::TAU / 12.;
            [x + rx * a.cos(), y + ry * a.sin()]
        });
        self.fill(color, &points, &[]);
    }
    fn line(&mut self, color: &str, width: f32, points: &[Pt]) {
        self.strokes.push(Stroke {
            brush: Brush::Pen,
            curve: Some(Curve::Natural),
            points: points.to_vec(),
            color: Some(color.into()),
            width: Some(width),
            ..Default::default()
        });
    }
    fn eye(&mut self, expression: &Expression, [x, y]: Pt, r: f32) {
        if *expression == Expression::Closed {
            self.line(INK, r * 0.48, &[[x - r, y], [x, y + 0.65 * r], [x + r, y]]);
        } else {
            self.oval(INK, [x, y], r, r * 1.32);
            self.oval("#FFFFFF", [x - r * 0.28, y - r * 0.55], r * 0.32, r * 0.33);
        }
    }
    fn skeleton(&mut self, bones: &[&[&str]], head: [f32; 2]) {
        let center = self.joints["head"];
        self.oval("#F0C183", center, head[0], head[1]);
        for chain in bones {
            for pair in chain.windows(2) {
                self.line(
                    "#345367",
                    0.95,
                    &[self.joints[pair[0]], self.joints[pair[1]]],
                );
            }
        }
        let points: Vec<Pt> = self.joints.values().copied().collect();
        for p in points {
            self.oval("#CD4936", p, 1.05, 1.05);
        }
    }
}

impl FigureArgs {
    fn drawing(&self) -> Result<Drawing> {
        for c in self.color.iter().chain(&self.skin) {
            ensure!(
                c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|v| v.is_ascii_hexdigit()),
                "use a color like #337766"
            );
        }
        let mut d = Drawing::default();
        ensure!(
            self.subject == Subject::Custom || (self.joints.is_empty() && self.bones.is_empty()),
            "joints and bones require subject custom"
        );
        match self.subject {
            Subject::Person => person::draw(self, &mut d)?,
            Subject::Custom => rig::draw(self, &mut d)?,
            _ => pet::draw(self, &mut d)?,
        }
        Ok(d)
    }

    // Built-in starter actors use frame fit without attachments. Return the
    // mirrored stroke envelope in the same 0..100 square used by run().
    pub(crate) fn frame_extent(&self) -> Result<[Pt; 2]> {
        ensure!(
            self.fit == Fit::Frame && self.parts.is_empty(),
            "expected plain starter actor"
        );
        let [mut lo, mut hi] = self.drawing()?.extent()?;
        if self.mirror {
            (lo[0], hi[0]) = (100. - hi[0], 100. - lo[0]);
        }
        Ok([lo, hi])
    }

    pub(crate) fn run(self, canvas: &mut Canvas) -> Result<Value> {
        let [l, t, r, b] = self.bounds.unwrap_or([0., 0., 100., 100.]);
        ensure!(
            [l, t, r, b].iter().all(|v| (0.0..=100.).contains(v)) && l < r && t < b,
            "bounds must be [left,top,right,bottom] within 0..100"
        );
        let w = canvas.width as f32 / 100.;
        let h = canvas.height as f32 / 100.;
        let side = ((r - l) * w).min((b - t) * h);
        ensure!(
            side >= 32.,
            "use a figure area at least 32 pixels wide and tall"
        );
        let mut d = self.drawing()?;
        rig::attach(
            &mut d,
            self.parts,
            self.mirror,
            self.style == Style::Skeleton,
            self.fit == Fit::Content,
        )?;
        let orient = |[x, y]: Pt| [if self.mirror { 100. - x } else { x }, y];
        let (scale, center) = if self.fit == Fit::Content {
            let [min, max] = d.extent()?;
            let center = orient([(min[0] + max[0]) * 0.5, (min[1] + max[1]) * 0.5]);
            // Leave 5% on each side for caps, antialiasing and curved edges.
            let scale = 0.9
                * ((r - l) * w / (max[0] - min[0]).max(1.))
                    .min(((b - t) * h) / (max[1] - min[1]).max(1.));
            (scale, center)
        } else {
            (side / 100., [50., 50.])
        };
        let origin = [
            (l + r) * w * 0.5 - scale * center[0],
            (t + b) * h * 0.5 - scale * center[1],
        ];
        let map = |p: Pt| {
            let [x, y] = orient(p);
            [origin[0] + scale * x, origin[1] + scale * y]
        };
        for stroke in &mut d.strokes {
            for p in &mut stroke.points {
                ensure!(
                    self.fit == Fit::Content || p.iter().all(|v| (0.0..=100.).contains(v)),
                    "pose leaves the frame, use fit content or move the target inward"
                );
                *p = map(*p);
            }
            if let Some(width) = &mut stroke.width {
                *width *= scale;
            }
        }
        let anchors: BTreeMap<_, _> = d.joints.iter().map(|(k, &p)| (k, map(p))).collect();
        let args = CurvesArgs {
            check: None,
            composition_id: self.composition_id.clone(),
            units: Units::Px,
            preview_only: self.preview_only,
            light: Light::None,
            antialias: true,
            strokes: d.strokes,
        };
        d.adjusted.dedup();
        let result = args.run(canvas)?;
        let mut report = json!({
            "composition_id":self.composition_id,"drawn":result["drawn"],"revision":result["revision"],
            "stroke_count":result["stroke_count"],"units":"px","anchors":anchors,
            "command_range":result["command_range"],
            "frame":[origin[0],origin[1],scale*100.,scale*100.],"local_anchors":d.joints,"adjusted_targets":d.adjusted
        });
        if self.return_strokes {
            let strokes = args
                .strokes
                .iter()
                .map(|s| {
                    let mut stroke = json!(s);
                    if let Some(fields) = stroke.as_object_mut() {
                        fields.retain(|k, v| match k.as_str() {
                            "corners" => !s.corners.is_empty(),
                            "closed" => s.closed,
                            _ => !v.is_null(),
                        });
                    }
                    stroke
                })
                .collect::<Vec<_>>();
            report["draw_curves"] = json!({"composition_id":self.composition_id,"units":"px",
                "antialias":true,"strokes":strokes});
        }
        Ok(report)
    }
}
