//! Sparse waypoints to replayable brush commands.
mod check;
pub(crate) mod figure;
mod gesture;
mod hand;
mod repeat;
use anyhow::{ensure, Result};
use storyseed_core::{Canvas, DrawCommand, GraphiteFeather, GraphiteTexture, Point};
use repeat::Repeat;
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CurvesArgs {
    pub composition_id: String,
    /// One or more strokes, back to front.
    strokes: Vec<Stroke>,
    /// Direction of the light source for all fills, e.g. top_left. Default none (flat).
    #[serde(default)]
    light: Light,
    /// Smooth edges on flat fills. Lit fills always have smooth edges.
    #[serde(default)]
    antialias: bool,
    /// Default percent (0..100). Use px for pixel anchors.
    #[serde(default)]
    units: Units,
    /// Validate and report positions without painting.
    #[serde(default)]
    preview_only: bool,
    /// Optional checks on this batch of open graphite strokes. Use preview_only:true to revise before painting.
    check: Option<check::Check>,
}

#[derive(Debug, Default, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Units {
    #[default]
    Percent,
    Px,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Light {
    #[default]
    #[serde(alias = "无")]
    None,
    #[serde(alias = "左上")]
    TopLeft,
    #[serde(alias = "右上")]
    TopRight,
    #[serde(alias = "左下")]
    BottomLeft,
    #[serde(alias = "右下")]
    BottomRight,
    #[serde(alias = "上")]
    Top,
    #[serde(alias = "下")]
    Bottom,
    #[serde(alias = "左")]
    Left,
    #[serde(alias = "右")]
    Right,
}

impl Light {
    fn direction(self) -> Option<[f32; 2]> {
        Some(match self {
            Self::None => return None,
            Self::TopLeft => [-1., -1.],
            Self::TopRight => [1., -1.],
            Self::BottomLeft => [-1., 1.],
            Self::BottomRight => [1., 1.],
            Self::Top => [0., -1.],
            Self::Bottom => [0., 1.],
            Self::Left => [-1., 0.],
            Self::Right => [1., 0.],
        })
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Brush {
    #[default]
    #[serde(alias = "墨笔")]
    Ink,
    #[serde(alias = "钢笔")]
    Pen,
    #[serde(alias = "铅笔")]
    Pencil,
    #[serde(alias = "石墨")]
    Graphite,
    /// Drag loose graphite from earlier paper-aware strokes on this layer.
    /// Use width, pressure and opacity. No color or fresh pigment.
    Stump,
    /// Kneaded eraser. Lift loose graphite to reveal the original paper or
    /// transparency on this layer. Use width, pressure and opacity. No color.
    Lift,
    #[serde(alias = "淡彩")]
    Wash,
    #[serde(alias = "水彩")]
    Watercolor,
    #[serde(alias = "毛发")]
    Fur,
    #[serde(alias = "填色")]
    Fill,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
enum GraphitePaper {
    Smooth,
    Medium,
    Sketch,
    Textured,
    Layered,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Grade {
    #[serde(rename = "8h", alias = "8H")]
    H8,
    #[serde(rename = "4h", alias = "4H")]
    H4,
    #[serde(rename = "2h", alias = "2H")]
    H2,
    #[serde(alias = "HB")]
    Hb,
    #[serde(rename = "2b", alias = "2B")]
    B2,
    #[serde(rename = "3b", alias = "3B")]
    B3,
    #[serde(rename = "4b", alias = "4B")]
    B4,
    #[serde(rename = "6b", alias = "6B")]
    B6,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Tip {
    Fine,
    Point,
    Side,
    Flat,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Touch {
    Flick,
    Taper,
    Gesture,
    Classic,
}

impl Touch {
    // Arc length keeps the lift in the same place even on unevenly
    // sampled curves. Store the pressure samples for editing and replay.
    fn shape(self, path: &mut [Point]) {
        let pressure: fn(f32) -> f32 = match self {
            Self::Gesture => return gesture::shape(path),
            Self::Flick => |t| 0.82 * (1. - t * t).powi(2),
            Self::Taper => |t| 0.82 * (4. * t * (1. - t)).powi(2),
            Self::Classic => |_| 0.62,
        };
        let mut distance = 0.;
        let mut prev = path[0];
        let total: f32 = path
            .windows(2)
            .map(|p| (p[1].x - p[0].x).hypot(p[1].y - p[0].y))
            .sum();
        if total <= 0. {
            return;
        }
        for p in path {
            distance += (p.x - prev.x).hypot(p.y - prev.y);
            let t = (distance / total).min(1.);
            p.pressure = pressure(t);
            prev = *p;
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Curve {
    Bounded,
    Natural,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Side {
    Left,
    Right,
}

fn feather_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({
        "anyOf": [
            {"type":"number", "minimum":0, "maximum":1},
            {"type":"array", "minItems":2, "maxItems":2,
             "items":{"type":"number", "minimum":0, "maximum":1}}
        ]
    })
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Stroke {
    /// Optional canvas-wide group for review_drawing. Includes all repeats.
    #[serde(skip_serializing_if = "Option::is_none")]
    object_id: Option<String>,
    /// Ordered [x,y] waypoints from the top left. Two or more, three for loops.
    points: Vec<[f32; 2]>,
    /// natural for rounded outlines. Default bounded except fur and strokes with corners.
    curve: Option<Curve>,
    /// 1-based point numbers to keep sharp on a natural outline, e.g. [2,5] for ears.
    #[serde(default)]
    corners: Vec<usize>,
    /// ink tapers both ends. fill closes automatically.
    #[serde(default)]
    brush: Brush,
    /// Lift only. Retrace the exact same path 1..8 times in one command.
    /// Use for fine highlights to preserve partial pixel coverage.
    #[serde(skip_serializing_if = "Option::is_none")]
    passes: Option<u8>,
    /// Fill only. Override the shared light or choose none for a flat background.
    light: Option<Light>,
    /// Lit fill only. Cast a soft shadow, default true.
    shadow: Option<bool>,
    /// Lit fill only. Highlight strength from 0 (matte) to 1 (polished), default 0.45.
    gloss: Option<f32>,
    /// Graphite only. From hard/light to soft/dark: 8h, 4h, 2h, hb (default), 2b, 3b, 4b, 6b.
    #[serde(skip_serializing_if = "Option::is_none")]
    grade: Option<Grade>,
    /// Graphite only. Choose sketch for fine fibres or textured for grain that survives reduction.
    /// Layered keeps coarse fibres at light pressure and softens them under repeated firm shading.
    /// Use the same paper on successive strokes for grade-dependent
    /// layering on the same sheet. Enables buildup by default. Omit for legacy transfer.
    #[serde(skip_serializing_if = "Option::is_none")]
    paper: Option<GraphitePaper>,
    /// On an 8H, 4H or 2H underdrawing, preserve pressure texture under
    /// softer graphite. Defaults to medium paper. Use the same paper on top.
    #[serde(skip_serializing_if = "Option::is_none")]
    imprint: Option<bool>,
    /// Graphite only. Set true to darken a stroke where it returns to the same area.
    #[serde(skip_serializing_if = "Option::is_none")]
    buildup: Option<bool>,
    /// Graphite only. Point for lines (default), fine to reduce grain gaps in
    /// thin details without changing width, side for shading, flat for
    /// broad back-and-forth strokes. Flat defaults to medium paper and buildup.
    #[serde(skip_serializing_if = "Option::is_none")]
    tip: Option<Tip>,
    /// Graphite only. 0 keeps the original edge, 1 fades from the centre.
    /// A number for both edges or [left,right] along the stroke.
    /// Moving right, [0,1] keeps the upper edge sharp and fades the lower edge.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(schema_with = "feather_schema", default)]
    feather: Option<GraphiteFeather>,
    /// Graphite only. flick lifts at the end, taper at both ends, gesture presses
    /// early and accents bends before a long release. Use instead of
    /// pressure on open paths. classic reproduces the original graphite engine.
    #[serde(skip_serializing_if = "Option::is_none")]
    touch: Option<Touch>,
    /// Open graphite only. Vary bend and pressure between fixed waypoints,
    /// independently on each repeat. 0 (default) to 1. Try 0.55 for sketching.
    #[serde(skip_serializing_if = "Option::is_none")]
    hand: Option<f32>,
    /// Open graphite only, 0..1. Continuous variation across guide points.
    /// Pins endpoints and corners. Use instead of hand. Keeps explicit pressure.
    #[serde(skip_serializing_if = "Option::is_none")]
    flow: Option<f32>,
    /// #RRGGBB. Default #203A38, graphite #242426.
    color: Option<String>,
    /// Diameter (fur length for fur) in percent of shorter side, or pixels in px mode.
    width: Option<f32>,
    /// Fur only. Side when moving along the guide. Left (default) points up on a left-to-right guide.
    side: Option<Side>,
    /// Fur only. Hair count from 1 to 512, automatic by default.
    strands: Option<u16>,
    /// Fur or graphite with hand or flow. Change this integer for a different reproducible pattern.
    seed: Option<u32>,
    /// Optional pressure per waypoint, 0..1.
    pressure: Option<Vec<f32>>,
    /// Connect last point to first.
    #[serde(default)]
    closed: bool,
    /// 0..1. Defaults depend on brush.
    opacity: Option<f32>,
    /// Watercolor only, 0..1. More water spreads and dilutes the pigment. Default 0.65.
    water: Option<f32>,
    /// Paper texture 0..1. Default 0.55 for watercolor and 0.75 for graphite.
    grain: Option<f32>,
    /// Repeat around the first point by default. Add step for rows, along for a guide, or to for a second contour.
    #[serde(skip_serializing_if = "Option::is_none")]
    repeat: Option<Repeat>,
}

// Harmonic mean of neighboring slopes, zero at extrema. Each coordinate
// stays between its endpoints, including sharp changes of direction.
fn tangent(a: f32, b: f32) -> f32 {
    if a * b <= 0. {
        0.
    } else {
        2. * a * b / (a + b)
    }
}

fn smooth(points: &[[f32; 2]], closed: bool, pressure: Option<&[f32]>, taper: bool) -> Vec<Point> {
    sample_curve(points, closed, pressure, taper, None)
}

struct Contour {
    size: [f32; 2],
    sharp: Vec<bool>,
}

// Centripetal Catmull-Rom derivatives in pixel space. Unequal intervals
// shorten the handles next to closely spaced points.
fn derivative(a: [f32; 2], b: [f32; 2], c: [f32; 2], dt: f32) -> [f32; 2] {
    let prev = interval(a, b);
    let next = interval(b, c);
    std::array::from_fn(|k| {
        dt * ((b[k] - a[k]) * (next / prev) + (c[k] - b[k]) * (prev / next)) / (prev + next)
    })
}

fn interval(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1]).sqrt().max(0.0001)
}

fn sample_steps(b: [f32; 2], c: [f32; 2]) -> usize {
    (((c[0] - b[0]).hypot(c[1] - b[1]) / 3.).ceil() as usize).clamp(12, 256)
}

fn sample_curve(
    points: &[[f32; 2]],
    closed: bool,
    pressure: Option<&[f32]>,
    taper: bool,
    contour: Option<&Contour>,
) -> Vec<Point> {
    let n = points.len();
    let mut path: Vec<Point> = Vec::new();
    let mut distance = 0.;
    let mut distances = Vec::new();
    for i in 0..if closed { n } else { n - 1 } {
        let j = (i + 1) % n;
        let (a, b, c, d) = (
            points[(i + n - 1) % n],
            points[i],
            points[j],
            points[(j + 1) % n],
        );
        let steps = sample_steps(b, c);
        let handles = contour.map(|shape| {
            let dt = interval(b, c);
            let chord = [c[0] - b[0], c[1] - b[1]];
            let mut left = if shape.sharp[i] || (!closed && i == 0) {
                chord
            } else {
                derivative(a, b, c, dt)
            };
            let mut right = if shape.sharp[j] || (!closed && j == n - 1) {
                chord
            } else {
                derivative(b, c, d, dt)
            };
            // Keep equivalent cubic Bezier handles inside the page.
            for k in 0..2 {
                left[k] = left[k].clamp(-3. * b[k], 3. * (shape.size[k] - b[k]));
                right[k] = right[k].clamp(3. * (c[k] - shape.size[k]), 3. * c[k]);
            }
            (left, right)
        });
        for step in (if i == 0 { 0 } else { 1 })..=steps {
            let t = step as f32 / steps as f32;
            let u = 1. - t;
            let coord = |k: usize| {
                let delta = c[k] - b[k];
                if let Some((left, right)) = handles {
                    if step == steps {
                        return c[k];
                    }
                    return b[k]
                        + delta * t * t * (3. - 2. * t)
                        + t * u * (u * left[k] - t * right[k]);
                }
                let left = if !closed && i == 0 {
                    delta
                } else {
                    tangent(b[k] - a[k], delta)
                };
                let right = if !closed && j == n - 1 {
                    delta
                } else {
                    tangent(delta, d[k] - c[k])
                };
                b[k] + delta * t * t * (3. - 2. * t) + t * u * (u * left - t * right)
            };
            let p = Point::new(
                coord(0),
                coord(1),
                pressure.map_or(1., |v| v[i] * u + v[j] * t),
            );
            if let Some(prev) = path.last() {
                distance += (p.x - prev.x).hypot(p.y - prev.y);
            }
            distances.push(distance);
            path.push(p);
        }
    }
    if taper && !closed && pressure.is_none() && distance > 0. {
        for (p, s) in path.iter_mut().zip(distances) {
            let t = s / distance;
            p.pressure = 0.06 + 0.94 * (4. * t * (1. - t)).max(0.).powf(0.78);
        }
    }
    path
}

impl Stroke {
    fn command(
        &self,
        scale: [f32; 2],
        limit: [f32; 2],
        unit: f32,
        short: f32,
        light: Light,
    ) -> Result<DrawCommand> {
        let fill = self.brush == Brush::Fill;
        ensure!(
            fill || self.light.is_none(),
            "stroke light requires brush fill"
        );
        let direction = self.light.unwrap_or(light).direction();
        ensure!(
            (fill && direction.is_some()) || (self.shadow.is_none() && self.gloss.is_none()),
            "shadow and gloss require brush fill with a light direction"
        );
        let gloss = self.gloss.unwrap_or(0.45);
        ensure!((0.0..=1.).contains(&gloss), "gloss must be 0 to 1");
        let closed = self.closed || fill;
        ensure!(
            (if closed { 3 } else { 2 }..=256).contains(&self.points.len()),
            "use 2 to 256 points (at least 3 for a loop)"
        );
        ensure!(
            self.points
                .iter()
                .all(|p| (0..2).all(|k| (0.0..=limit[k]).contains(&p[k]))),
            "points must be within [0,0] to {:?}",
            limit
        );
        ensure!(
            self.pressure.as_ref().is_none_or(
                |v| v.len() == self.points.len() && v.iter().all(|p| (0.0..=1.).contains(p))
            ),
            "pressure needs one value from 0 to 1 per point"
        );
        ensure!(
            !fill || (self.width.is_none() && self.pressure.is_none()),
            "remove width and pressure for fill"
        );
        let graphite = self.brush == Brush::Graphite;
        if let Some(feather) = self.feather {
            ensure!(graphite && feather.is_valid(),
                "feather requires graphite and a number or [left,right] in 0..1");
        }
        if let Some(passes) = self.passes {
            ensure!(self.brush == Brush::Lift && (1..=8).contains(&passes),
                "passes requires brush lift and a count from 1 to 8");
        }
        let color = self
            .color
            .as_deref()
            .unwrap_or(if graphite { "#242426" } else { "#203A38" });
        ensure!(
            color.len() == 7
                && color.starts_with('#')
                && color[1..].bytes().all(|b| b.is_ascii_hexdigit()),
            "use a color like #336699"
        );
        ensure!(
            graphite
                || (self.grade.is_none()
                    && self.paper.is_none()
                    && self.imprint.is_none()
                    && self.tip.is_none()
                    && self.touch.is_none()
                    && self.buildup.is_none()),
            "grade, paper, imprint, tip, touch and buildup require brush graphite"
        );
        ensure!(
            self.water.is_none() || self.brush == Brush::Watercolor,
            "water requires brush watercolor"
        );
        ensure!(
            self.grain.is_none() || graphite || self.brush == Brush::Watercolor,
            "grain requires brush watercolor or graphite"
        );
        ensure!(
            self.hand.is_none() || self.flow.is_none(),
            "choose hand or flow, not both"
        );
        if let Some(amount) = self.hand.or(self.flow) {
            ensure!(
                graphite && !closed && self.touch != Some(Touch::Classic),
                "hand or flow requires an open graphite stroke without classic touch"
            );
            ensure!((0.0..=1.).contains(&amount), "hand or flow must be 0 to 1");
        }
        ensure!(
            self.brush == Brush::Fur || (self.strands.is_none() && self.side.is_none()),
            "side and strands require brush fur"
        );
        ensure!(
            self.seed.is_none() || self.brush == Brush::Fur || self.hand.or(self.flow).is_some(),
            "stroke seed requires fur or graphite with hand or flow"
        );
        let (width, alpha, hardness) = match self.brush {
            Brush::Ink => (1.6, 1., 0.86),
            Brush::Pen => (0.45, 1., 0.95),
            Brush::Pencil => (0.65, 0.85, 0.65),
            Brush::Graphite => (
                if matches!(self.tip, Some(Tip::Side | Tip::Flat)) {
                    3.6
                } else {
                    0.42
                },
                1.,
                0.,
            ),
            Brush::Stump => (6., 0.8, 0.),
            Brush::Lift => (3., 1., 0.),
            Brush::Wash => (7., 0.33, 0.18),
            Brush::Watercolor => (8., 0.78, 0.),
            Brush::Fur => (3., 0.9, 0.),
            Brush::Fill => (0., 1., 1.),
        };
        let opacity = self.opacity.unwrap_or(alpha);
        ensure!((0.0..=1.).contains(&opacity), "opacity must be 0 to 1");
        let mut points: Vec<_> = self
            .points
            .iter()
            .map(|[x, y]| [x * scale[0], y * scale[1]])
            .collect();
        if closed && points.first() == points.last() {
            points.pop();
            ensure!(points.len() >= 3, "use three distinct points for a loop");
        }
        ensure!(
            points.windows(2).all(|w| w[0] != w[1]),
            "remove repeated adjacent points"
        );
        let natural = self.curve == Some(Curve::Natural)
            || (self.curve.is_none() && (self.brush == Brush::Fur || !self.corners.is_empty()));
        ensure!(
            natural || self.corners.is_empty(),
            "corners require curve natural; omit curve or use natural"
        );
        let contour = if natural {
            let mut sharp = vec![false; points.len()];
            for &number in &self.corners {
                ensure!(
                    (1..=points.len()).contains(&number),
                    "corners use point numbers 1 to {}",
                    points.len()
                );
                sharp[number - 1] = true;
            }
            Some(Contour {
                size: [scale[0] * limit[0], scale[1] * limit[1]],
                sharp,
            })
        } else {
            None
        };
        let mut path = sample_curve(
            &points,
            closed,
            self.pressure.as_deref(),
            self.brush == Brush::Ink,
            contour.as_ref(),
        );
        if fill {
            if let Some(light) = direction {
                return Ok(DrawCommand::LitFill {
                    vertices: path,
                    color: color.into(),
                    opacity,
                    light,
                    shadow: self.shadow.unwrap_or(true),
                    gloss,
                });
            }
            return Ok(DrawCommand::FillPath {
                vertices: path,
                color: color.into(),
                opacity,
            });
        }
        let diameter = self.width.map_or(width * short / 100., |v| v * unit);
        ensure!(
            diameter > 0. && diameter <= 1024.,
            "width must be positive and at most 1024 pixels after scaling"
        );
        if matches!(self.brush, Brush::Stump | Brush::Lift) {
            ensure!(self.color.is_none(), "stump and lift work on existing graphite, remove color");
            if self.pressure.is_none() {
                for p in &mut path {
                    p.pressure = 0.62;
                }
            }
            let radius = diameter / 2.;
            return Ok(if self.brush == Brush::Lift {
                DrawCommand::GraphiteLift { points: path, radius, opacity, passes: self.passes.unwrap_or(1) }
            } else {
                DrawCommand::GraphiteSmudge { points: path, radius, opacity }
            });
        }
        if graphite {
            let grain = self.grain.unwrap_or(0.75);
            ensure!((0.0..=1.).contains(&grain), "grain must be 0 to 1");
            let softness = match self.grade.as_ref().unwrap_or(&Grade::Hb) {
                Grade::H8 => -0.33,
                Grade::H4 => -0.15,
                Grade::H2 => 0.,
                Grade::Hb => 0.35,
                Grade::B2 => 0.65,
                Grade::B3 => 0.75,
                Grade::B4 => 0.83,
                Grade::B6 => 1.,
            };
            let flat = self.tip == Some(Tip::Flat);
            let fine = self.tip == Some(Tip::Fine);
            ensure!(
                !fine || self.touch != Some(Touch::Classic),
                "fine tip cannot use classic touch"
            );
            let imprint = self.imprint.unwrap_or(false);
            ensure!(
                !imprint || softness <= 0.,
                "imprint needs a hard graphite grade: 8h, 4h or 2h"
            );
            let tooth = match self.paper {
                Some(GraphitePaper::Smooth) => Some(0.25),
                Some(GraphitePaper::Medium | GraphitePaper::Sketch | GraphitePaper::Textured | GraphitePaper::Layered) => Some(0.75),
                None => (flat || imprint).then_some(0.75),
            };
            let buildup = self.buildup.unwrap_or(tooth.is_some());
            ensure!(
                !(buildup || tooth.is_some()) || self.touch != Some(Touch::Classic),
                "remove classic for graphite buildup or paper"
            );
            if let Some(touch @ (Touch::Flick | Touch::Taper | Touch::Gesture)) = self.touch {
                ensure!(
                    !closed && self.pressure.is_none(),
                    "flick, taper and gesture need an open graphite path without pressure"
                );
                touch.shape(&mut path);
            } else if self.pressure.is_none() {
                for p in &mut path {
                    p.pressure = 0.62;
                }
            }
            // Repeats are varied after placement, once per copy. Single strokes
            // also go through here when the spacing checker tries candidate paths.
            if self.repeat.is_none() {
                self.vary_hand(&mut path, scale, limit, 0);
            }
            return Ok(DrawCommand::Graphite {
                points: path,
                radius: diameter / 2.,
                color: color.into(),
                opacity,
                softness,
                grain,
                side: flat || self.tip == Some(Tip::Side),
                flat,
                imprint,
                fine,
                feather: self.feather.unwrap_or_default(),
                texture: match self.paper {
                    Some(GraphitePaper::Sketch) => GraphiteTexture::Sketch,
                    Some(GraphitePaper::Textured) => GraphiteTexture::Textured,
                    Some(GraphitePaper::Layered) => GraphiteTexture::Layered,
                    _ => GraphiteTexture::Standard,
                },
                refined: self.touch != Some(Touch::Classic),
                buildup,
                tooth,
            });
        }
        if self.brush == Brush::Fur {
            let total: f32 = path
                .windows(2)
                .map(|w| (w[0].x - w[1].x).hypot(w[0].y - w[1].y))
                .sum();
            ensure!(total > 0., "fur guide needs two distinct points");
            // Fade open tufts into the surrounding coat. Explicit pressure
            // takes precedence and closed guides have no visible seam.
            if !closed && self.pressure.is_none() {
                let mut distance = 0.;
                let mut previous = path[0];
                for p in &mut path {
                    distance += (p.x - previous.x).hypot(p.y - previous.y);
                    let t = (distance / total).clamp(0., 1.);
                    let edge = (t.min(1. - t) * 5.).min(1.);
                    p.pressure = 0.23 + 0.77 * edge.sqrt();
                    previous = *p;
                }
            }
            let strands = self.strands.unwrap_or_else(|| {
                (total / (diameter * 0.14).max(short / 700.))
                    .ceil()
                    .clamp(1., 512.) as u16
            });
            ensure!((1..=512).contains(&strands), "use 1 to 512 strands");
            return Ok(DrawCommand::Fur {
                points: path,
                length: diameter,
                color: color.into(),
                opacity,
                strands,
                right: self.side == Some(Side::Right),
                seed: self.seed.unwrap_or_default(),
            });
        }
        if self.brush == Brush::Watercolor {
            let water = self.water.unwrap_or(0.65);
            let grain = self.grain.unwrap_or(0.55);
            ensure!(
                (0.0..=1.).contains(&water) && (0.0..=1.).contains(&grain),
                "water and grain must be 0 to 1"
            );
            return Ok(DrawCommand::Watercolor {
                points: path,
                radius: diameter / 2.,
                color: color.into(),
                opacity,
                water,
                grain,
            });
        }
        let pencil = self.brush == Brush::Pencil;
        let brush =
            serde_json::from_value(json!({"size":diameter/2.,"color":color,"opacity":opacity,
            "hardness":hardness,"texture":if pencil{"pencil"}else{"none"},
            "position_jitter":if pencil{0.16}else{0.},"spacing":0.16}))?;
        Ok(DrawCommand::CurveStroke {
            points: path,
            brush,
        })
    }
}

impl CurvesArgs {
    pub fn run(&self, canvas: &mut Canvas) -> Result<Value> {
        ensure!(
            (1..=128).contains(&self.strokes.len()),
            "use 1 to 128 strokes"
        );
        let (w, h) = (canvas.width as f32, canvas.height as f32);
        let short = w.min(h);
        let (scale, limit, unit) = if self.units == Units::Percent {
            ([w / 100., h / 100.], [100., 100.], short / 100.)
        } else {
            ([1., 1.], [w, h], 1.)
        };
        let count: usize = self
            .strokes
            .iter()
            .map(|s| s.repeat.as_ref().map_or(1, |r| r.count as usize))
            .sum();
        ensure!(count <= 256, "use at most 256 strokes after repeating");
        let mut commands = Vec::with_capacity(count);
        let mut anchors = Vec::new();
        let mut samples = 0;
        let mut tags = Vec::new();
        let offset = canvas.command_count();
        for (i, stroke) in self.strokes.iter().enumerate() {
            let batch_start = commands.len();
            let first = offset + batch_start + 1;
            let build = |s: &Stroke| s.command(scale, limit, unit, short, self.light);
            let result = if let Some(repeat) = &stroke.repeat {
                repeat.expand(stroke, scale, limit, &mut samples, &mut commands, build)
            } else {
                build(stroke).map(|command| {
                    let info = repeat::anchors(&command);
                    commands.push(command);
                    info
                })
            };
            anchors.push(result.map_err(|e| anyhow::anyhow!("stroke {}: {e}", i + 1))?);
            if let Some(id) = stroke.object_id.as_deref() {
                ensure!(!id.trim().is_empty() && id.len() <= 128, "object_id must be nonblank and at most 128 bytes");
                tags.extend((batch_start..commands.len()).map(|j| (j, id)));
                anchors[i]["object_id"] = json!(id);
            }
            anchors[i]["command_range"] = json!([first, offset + commands.len()]);
        }
        let feedback = self
            .check
            .as_ref()
            .map(|check| check.inspect(&commands, &self.strokes, scale, limit, unit))
            .transpose()?;
        if !self.preview_only {
            if self.antialias {
                for cmd in &mut commands {
                    if let DrawCommand::FillPath {
                        vertices,
                        color,
                        opacity,
                    } = cmd
                    {
                        *cmd = DrawCommand::SmoothFill {
                            vertices: std::mem::take(vertices),
                            color: std::mem::take(color),
                            opacity: *opacity,
                        };
                    }
                }
            }
            canvas.apply_tagged_group(&commands, &tags)?;
        }
        let mut report = json!({"composition_id":self.composition_id,"drawn":!self.preview_only,"revision":canvas.revision,"units":"px","strokes":anchors,"stroke_count":commands.len()});
        report["command_range"] = json!([offset + 1, offset + commands.len()]);
        if let Some(feedback) = feedback {
            report["check"] = feedback;
        }
        let strands: u32 = commands
            .iter()
            .filter_map(|command| match command {
                DrawCommand::Fur { strands, .. } => Some(u32::from(*strands)),
                _ => None,
            })
            .sum();
        if strands > 0 {
            report["strand_count"] = json!(strands);
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn input(strokes: Value) -> CurvesArgs {
        serde_json::from_value(json!({"composition_id":"test","strokes":strokes})).unwrap()
    }

    #[test]
    fn passes_through_extrema_and_preserves_pressure() {
        let points = [[0., 10.], [50., 0.], [51., 10.]];
        let path = smooth(&points, false, Some(&[0.1, 0.9, 0.3]), true);
        assert!(path
            .iter()
            .any(|p| p.x == 50. && p.y == 0. && p.pressure == 0.9));
        assert!(path.iter().all(|p| (0.0..=10.).contains(&p.y)));
        assert_eq!(path.last().unwrap().pressure, 0.3);
        let ink = smooth(&points, false, None, true);
        assert!(ink[0].pressure < 0.1 && ink.iter().any(|p| p.pressure > 0.95));
    }

    #[test]
    fn dense_wide_strokes_keep_painting() {
        for size in [100, 400] {
            let mut canvas = Canvas::new(size, size, 72, None).unwrap();
            let points: Vec<_> = (10..=90).map(|x| [x, 50]).collect();
            input(json!([{"points":points,"width":24,"brush":"pen"}]))
                .run(&mut canvas)
                .unwrap();
            let pixels = canvas.render();
            for x in size / 10..size * 9 / 10 {
                assert_eq!(pixels[((size / 2 * size + x) * 4 + 3) as usize], 255);
            }
        }
    }

    #[test]
    fn preview_units_undo_and_all_media() {
        let mut canvas = Canvas::new(200, 100, 72, None).unwrap();
        let blank = canvas.render();
        let mut args = input(json!([
            {"brush":"fill","points":[[10,20],[50,30],[30,50]]},
            {"brush":"pencil","points":[[5,15],[80,20]]},
            {"brush":"wash","points":[[5,35],[80,45]]},
            {"points":[[20,90],[70,20]]}
        ]));
        args.preview_only = true;
        let a = args.run(&mut canvas).unwrap();
        assert_eq!(a["strokes"][0]["start"], json!([20.0, 20.0]));
        assert_eq!(a["strokes"][0]["start"], a["strokes"][0]["end"]);
        assert_eq!(blank, canvas.render());
        args.units = Units::Px;
        args.preview_only = false;
        let b = args.run(&mut canvas).unwrap();
        assert_eq!(b["strokes"][0]["start"], json!([10.0, 20.0]));
        let painted = canvas.render();
        assert_ne!(painted, blank);
        canvas.undo(1).unwrap();
        assert_eq!(canvas.render(), blank);
        canvas.redo(1).unwrap();
        assert_eq!(canvas.render(), painted);
    }

    #[test]
    fn paired_feather_accepts_two_fractions_only_and_preserves_repeats() {
        let mut c = Canvas::new(180, 120, 72, None).unwrap();
        for value in [json!([]), json!([0]), json!([1,0,1]), json!([1,"0"])] {
            let args = json!({"composition_id":"x","strokes":[
                {"brush":"graphite","points":[[10,10],[90,10]],"feather":value}
            ]});
            assert!(serde_json::from_value::<CurvesArgs>(args).is_err());
        }
        for pair in [[-0.1, 0.], [0.4, 1.01]] {
            assert!(input(json!([{"brush":"graphite","feather":pair,"points":[[20,10],[70,10]]}]))
                .run(&mut c).is_err());
        }
        let mut args = input(json!([{"brush":"graphite","width":18,"feather":[0.2,1],
            "points":[[20,20],[80,20]], "repeat":{"count":2,"step":[0,40]}}]));
        args.preview_only = true;
        args.run(&mut c).unwrap();
        assert_eq!(c.command_count(), 0);
        args.preview_only = false;
        args.run(&mut c).unwrap();
        assert_eq!(c.command_count(), 2);
        for cmd in c.command_history() {
            let DrawCommand::Graphite { feather, .. } = cmd else { panic!() };
            assert_eq!(feather.sides(), [0.2, 1.]);
        }
    }

    #[test]
    fn feather_is_graphite_only_and_repeats_without_preview_mutation() {
        let mut c = Canvas::new(180, 120, 72, None).unwrap();
        for (brush, value) in [("graphite", -0.1), ("graphite", 1.01), ("ink", 0.5), ("lift", 1.)] {
            assert!(input(json!([{"brush":brush,"feather":value,"points":[[10,40],[90,40]]}]))
                .run(&mut c).is_err());
        }
        let mut a = input(json!([{"brush":"graphite","feather":0.75,"width":10,
            "points":[[20,30],[80,30]],"repeat":{"count":2,"step":[0,35]}}]));
        a.preview_only = true;
        a.run(&mut c).unwrap();
        assert_eq!(c.command_count(), 0);
        a.preview_only = false;
        a.run(&mut c).unwrap();
        assert_eq!(c.command_count(), 2);
        for cmd in c.command_history() {
            assert!(matches!(cmd, DrawCommand::Graphite { feather: GraphiteFeather::Uniform(0.75), .. }));
        }
    }

    #[test]
    fn graphite_paper_preserves_grade_order_and_supports_explicit_single_pass() {
        for paper in ["smooth", "medium"] {
            let mut prev = 0;
            for grade in ["8h", "4h", "2h", "hb", "2b", "3b", "4b", "6b"] {
                let mut c = Canvas::new(240, 100, 72, None).unwrap();
                input(json!([{"brush":"graphite","grade":grade,"paper":paper,
                    "tip":"side","width":18,"points":[[8,50],[92,50]]}]))
                .run(&mut c)
                .unwrap();
                let darkness: u32 = c.render().chunks_exact(4).map(|p| p[3] as u32).sum();
                assert!(darkness > prev, "{paper} {grade} {darkness} <= {prev}");
                prev = darkness;
                assert!(matches!(
                    c.command_history(),
                    [DrawCommand::Graphite {
                        tooth: Some(_),
                        buildup: true,
                        ..
                    }]
                ));
            }
        }
        let mut c = Canvas::new(100, 100, 72, None).unwrap();
        input(json!([{"brush":"graphite","paper":"medium","buildup":false,
                       "points":[[10,50],[90,50]]}]))
        .run(&mut c)
        .unwrap();
        assert!(matches!(
            c.command_history(),
            [DrawCommand::Graphite {
                tooth: Some(_),
                buildup: false,
                ..
            }]
        ));
    }

    #[test]
    fn flat_tip_selects_broad_medium_contact_without_extra_parameters() {
        let mut c = Canvas::new(240, 100, 72, None).unwrap();
        input(json!([
            {"brush":"graphite","tip":"flat","points":[[5,15],[95,15]]},
            {"brush":"graphite","tip":"flat","paper":"smooth","buildup":false,"points":[[5,85],[95,85]]}
        ])).run(&mut c).unwrap();
        assert!(matches!(c.command_history(),[
            DrawCommand::Graphite { flat:true, side:true, buildup:true, tooth:Some(0.75), radius, .. },
            DrawCommand::Graphite { flat:true, side:true, buildup:false, tooth:Some(0.25), .. }
        ] if *radius > 1.));
    }

    #[test]
    fn hard_underpainting_defaults_to_shared_medium_paper() {
        let mut c = Canvas::new(100, 100, 72, None).unwrap();
        input(json!([
            {"brush":"graphite","grade":"8H","imprint":true,"points":[[10,50],[90,50]]},
            {"brush":"graphite","grade":"3B","tip":"flat","points":[[50,10],[50,90]]}
        ]))
        .run(&mut c)
        .unwrap();
        assert!(matches!(
            c.command_history(),
            [
                DrawCommand::Graphite {
                    imprint: true,
                    tooth: Some(0.75),
                    buildup: true,
                    ..
                },
                DrawCommand::Graphite {
                    imprint: false,
                    tooth: Some(0.75),
                    ..
                }
            ]
        ));
    }

    #[test]
    fn graphite_grades_defaults_and_legacy_pencil() {
        let mut prev = 0;
        for grade in ["8H", "4h", "2h", "HB", "2B", "3B", "4b", "6b"] {
            let mut c = Canvas::new(180, 120, 72, None).unwrap();
            input(json!([{"brush":"graphite","grade":grade,"points":[[10,50],[90,50]]}]))
                .run(&mut c)
                .unwrap();
            let darkness: u32 = c.render().chunks_exact(4).map(|p| p[3] as u32).sum();
            assert!(darkness > prev);
            prev = darkness;
        }
        let mut c = Canvas::new(180, 120, 72, None).unwrap();
        input(json!([
            {"brush":"石墨","points":[[10,20],[90,20]]},
            {"brush":"graphite","tip":"side","points":[[10,50],[90,50]]},
            {"brush":"pencil","points":[[10,80],[90,80]]}
        ]))
        .run(&mut c)
        .unwrap();
        assert!(matches!(c.command_history(), [
            DrawCommand::Graphite { radius: a, side:false, .. },
            DrawCommand::Graphite { radius: b, side:true, .. },
            DrawCommand::CurveStroke { .. }
        ] if a < b));
    }

    #[test]
    fn graphite_pressure_ramps_across_page_shapes() {
        // A steep mirrored curve exercises row boundaries and clipping. Judge
        // whole strips, since individual flecks can be lighter than neighbors.
        for (w, h) in [(180, 320), (320, 180), (401, 401)] {
            for tip in ["point", "side"] {
                let mut c = Canvas::new(w, h, 72, None).unwrap();
                input(json!([{
                    "brush":"graphite","tip":tip,"width":4,"grade":"hb",
                    "points":[[50,0],[61,25],[50,50],[39,75],[50,100]],
                    "pressure":[0,0.25,0.5,0.75,1]
                }]))
                .run(&mut c)
                .unwrap();
                let pixels = c.render();
                let mass = |row: usize| {
                    let start = w as usize * (h as usize * row / 100);
                    pixels[4 * start..4 * (start + w as usize * 10)]
                        .chunks_exact(4)
                        .map(|p| p[3] as u32)
                        .sum::<u32>()
                };
                assert!(mass(9) < mass(85), "{tip} on {w} x {h}");
            }
        }
    }

    #[test]
    fn graphite_touch_follows_distance_and_survives_repeats() {
        for touch in ["flick", "taper"] {
            let mut c = Canvas::new(200, 100, 72, None).unwrap();
            let args = input(json!([{
                "brush":"graphite","touch":touch,
                "points":[[10,20],[11,20],[50,20],[90,20]],
                "repeat":{"count":2,"step":[0,50]}
            }]));
            args.run(&mut c).unwrap();
            assert_eq!(c.command_count(), 2);
            for cmd in c.command_history() {
                let DrawCommand::Graphite {
                    points,
                    refined: true,
                    ..
                } = cmd
                else {
                    panic!("expected a refined graphite command")
                };
                let mid = points.iter().find(|p| p.x == 100.).unwrap();
                assert_eq!(points.last().unwrap().pressure, 0.);
                if touch == "flick" {
                    assert!(points[0].pressure > mid.pressure);
                    assert!(points.windows(2).all(|p| p[0].pressure >= p[1].pressure));
                } else {
                    assert_eq!(points[0].pressure, 0.);
                    assert!(mid.pressure > 0.81);
                }
            }
        }
    }

    #[test]
    fn gesture_preview_and_repeat_replay_the_same_pressure_samples() {
        let mut c = Canvas::new(260, 180, 72, None).unwrap();
        let mut args = input(json!([{
            "brush":"graphite","touch":"gesture","paper":"medium","width":2,
            "points":[[9,12],[52,31],[90,14]],"repeat":{"count":2,"step":[0,44]}
        }]));
        args.preview_only = true;
        let preview = args.run(&mut c).unwrap();
        assert_eq!(c.command_count(), 0);
        args.preview_only = false;
        assert_eq!(args.run(&mut c).unwrap()["strokes"], preview["strokes"]);
        let samples: Vec<_> = c
            .command_history()
            .iter()
            .map(|cmd| {
                let DrawCommand::Graphite { points, .. } = cmd else {
                    panic!()
                };
                points.iter().map(|p| p.pressure).collect::<Vec<_>>()
            })
            .collect();
        assert_eq!(samples.len(), 2);
        assert_eq!(samples[0], samples[1]);
        assert_eq!(samples[0][0], 0.);
        assert_eq!(*samples[0].last().unwrap(), 0.);
        assert!(samples[0].iter().any(|&p| p > 0.7));
        let rendered = c.render();
        let restored = Canvas::from_project_bytes(&c.to_project_bytes().unwrap()).unwrap();
        assert_eq!(restored.render(), rendered);
        c.undo(1).unwrap();
        assert_ne!(c.render(), rendered);
        c.redo(1).unwrap();
        assert_eq!(c.render(), rendered);
    }

    #[test]
    fn lift_passes_are_local_to_each_repeated_path() {
        let mut c = Canvas::new(300, 200, 72, None).unwrap();
        for (brush, count) in [("lift", 0), ("lift", 9), ("graphite", 2), ("stump", 2), ("ink", 1)] {
            let args = input(json!([{"brush":brush,"passes":count,"points":[[10,50],[90,50]]}]));
            assert!(args.run(&mut c).is_err());
            assert_eq!(c.command_count(), 0);
        }
        input(json!([{"brush":"lift","passes":8,"points":[[10,30],[90,30]],
            "repeat":{"count":2,"step":[0,20]}}])).run(&mut c).unwrap();
        assert_eq!(c.command_count(), 2);
        for cmd in c.command_history() {
            assert!(matches!(cmd, DrawCommand::GraphiteLift { passes: 8, .. }));
        }
    }

    #[test]
    fn lift_preview_and_repeat_do_not_introduce_pigment() {
        let mut c = Canvas::new(300, 200, 72, None).unwrap();
        for extra in [json!({"color":"#ffffff"}), json!({"grade":"4b"}), json!({"paper":"smooth"})] {
            let mut stroke = json!({"brush":"lift","points":[[10,50],[90,50]]});
            stroke.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            assert!(input(json!([stroke])).run(&mut c).is_err());
        }
        let mut args = input(json!([
            {"brush":"graphite","grade":"6b","paper":"layered","width":20,"points":[[50,10],[50,90]]},
            {"brush":"lift","width":6,"points":[[30,40],[70,40]],"repeat":{"count":2,"step":[0,20]}}
        ]));
        args.preview_only = true;
        args.run(&mut c).unwrap();
        assert_eq!(c.command_count(),0);
        args.preview_only = false;
        args.run(&mut c).unwrap();
        assert_eq!(c.command_count(),3);
        for cmd in &c.command_history()[1..] {
            let DrawCommand::GraphiteLift { points, radius, opacity, passes } = cmd else { panic!() };
            assert_eq!(*passes, 1);
            assert_eq!((*radius,*opacity),(6.,1.));
            assert!(points.iter().all(|p| p.pressure == 0.62));
        }
    }

    #[test]
    fn stump_is_a_colorless_pressure_sensitive_tool() {
        let mut c = Canvas::new(160, 72, 72, None).unwrap();
        for extra in [json!({"color":"#ffffff"}),json!({"paper":"layered"}),json!({"grade":"4b"})] {
            let mut stroke = json!({"brush":"stump","points":[[10,50],[90,50]]});
            stroke.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            assert!(input(json!([stroke])).run(&mut c).is_err());
        }
        let mut args = input(json!([
            {"brush":"graphite","paper":"layered","grade":"6b","points":[[50,0],[50,100]],"width":8},
            {"brush":"stump","points":[[10,50],[90,50]],"width":30,"pressure":[1,0],
             "repeat":{"count":2,"step":[0,10]}}
        ]));
        args.preview_only = true;
        args.run(&mut c).unwrap();
        assert_eq!(c.command_count(),0);
        args.preview_only = false;
        args.run(&mut c).unwrap();
        assert_eq!(c.command_count(),3);
        let DrawCommand::GraphiteSmudge { points, .. } = &c.command_history()[1] else { panic!() };
        assert_eq!(points[0].pressure, 1.);
        assert_eq!(points.last().unwrap().pressure, 0.);
    }

    #[test]
    fn layered_paper_uses_soft_deposits_without_changing_the_default() {
        let mut c = Canvas::new(160, 72, 72, None).unwrap();
        let args = input(json!([
            {"brush":"graphite","paper":"layered","grade":"4b","tip":"flat",
             "width":20,"points":[[10,50],[90,50],[10,50]]},
            {"brush":"graphite","grade":"4b","tip":"flat","points":[[10,40],[90,40]]}
        ]));
        args.run(&mut c).unwrap();
        assert!(matches!(c.command_history(), [
            DrawCommand::Graphite { texture: GraphiteTexture::Layered, tooth: Some(0.75), buildup: true, .. },
            DrawCommand::Graphite { texture: GraphiteTexture::Standard, .. }
        ]));
    }

    #[test]
    fn sketch_paper_preserves_tip_and_group_history() {
        let mut c = Canvas::new(240, 180, 72, None).unwrap();
        let mut args = input(json!([
            {"brush":"graphite","grade":"4h","paper":"sketch","imprint":true,
             "tip":"flat","points":[[50,5],[50,95]],"width":14},
            {"brush":"graphite","grade":"6b","paper":"sketch","tip":"fine",
             "points":[[10,20],[90,20]],"width":8,"repeat":{"count":2,"step":[0,40]}}
        ]));
        let blank = c.render();
        args.preview_only = true;
        let preview = args.run(&mut c).unwrap();
        assert_eq!(c.command_count(), 0);
        args.preview_only = false;
        assert_eq!(args.run(&mut c).unwrap()["strokes"], preview["strokes"]);
        assert_eq!(c.command_count(), 3);
        for (i, cmd) in c.command_history().iter().enumerate() {
            let DrawCommand::Graphite {
                texture: GraphiteTexture::Sketch,
                tooth: Some(0.75),
                buildup: true,
                flat,
                fine,
                ..
            } = cmd
            else {
                panic!()
            };
            assert_eq!(*flat, i == 0);
            assert_eq!(*fine, i > 0);
        }
        let page = c.render();
        assert_ne!(page, blank);
        c.undo(1).unwrap();
        assert_eq!(c.render(), blank);
        c.redo(1).unwrap();
        assert_eq!(c.render(), page);
    }

    #[test]
    fn fine_tip_keeps_the_requested_pressure_and_width_on_repeats() {
        let mut c = Canvas::new(240, 120, 72, None).unwrap();
        let mut args = input(
            json!([{"brush":"graphite","grade":"4h","paper":"smooth","imprint":true,
            "tip":"fine","points":[[10,20],[90,20]],"pressure":[0.17,0.33],"width":1,
            "repeat":{"count":2,"step":[0,30]}}]),
        );
        args.preview_only = true;
        let result = args.run(&mut c).unwrap();
        assert_eq!(result["stroke_count"], 2);
        assert_eq!(c.command_count(), 0);
        args.preview_only = false;
        args.run(&mut c).unwrap();
        assert_eq!(c.command_count(), 2);
        for cmd in c.command_history() {
            let DrawCommand::Graphite {
                fine: true,
                side: false,
                imprint: true,
                radius,
                points,
                ..
            } = cmd
            else {
                panic!()
            };
            assert!((*radius - 0.6).abs() < 1e-5);
            assert_eq!(points[0].pressure, 0.17);
            assert_eq!(points.last().unwrap().pressure, 0.33);
        }
    }

    #[test]
    fn graphite_classic_keeps_explicit_pressure() {
        let mut c = Canvas::new(90, 80, 72, None).unwrap();
        input(
            json!([{"brush":"graphite","touch":"classic","pressure":[0.1,0.91],
            "points":[[5,10],[80,20]]}]),
        )
        .run(&mut c)
        .unwrap();
        let DrawCommand::Graphite {
            points,
            refined: false,
            ..
        } = &c.command_history()[0]
        else {
            panic!("expected the original graphite engine")
        };
        assert_eq!(points[0].pressure, 0.1);
        assert_eq!(points.last().unwrap().pressure, 0.91);
    }

    #[test]
    fn graphite_repeat_preview_matches_group() {
        let mut c = Canvas::new(200, 160, 72, None).unwrap();
        let mut args = input(json!([{
            "brush":"graphite","grade":"2b","tip":"side","pressure":[0.1,0.9,0.2],
            "points":[[8,12],[40,15],[90,12]],"repeat":{"count":4,"step":[0,22]}
        }]));
        args.preview_only = true;
        let preview = args.run(&mut c).unwrap();
        assert!(c.command_history().is_empty());
        args.preview_only = false;
        assert_eq!(args.run(&mut c).unwrap()["strokes"], preview["strokes"]);
        assert_eq!(c.command_history().len(), 4);
        c.undo(1).unwrap();
        assert!(c.render().chunks_exact(4).all(|p| p[3] == 0));
    }

    #[test]
    fn graphite_rejects_mixed_settings_before_drawing() {
        let mut c = Canvas::new(100, 80, 72, None).unwrap();
        for mut bad in [
            json!({"brush":"pen","grade":"2b"}),
            json!({"brush":"pencil","tip":"side"}),
            json!({"brush":"pen","imprint":true}),
            json!({"brush":"graphite","grade":"2b","imprint":true}),
            json!({"brush":"graphite","grade":"2h","touch":"classic","imprint":true}),
            json!({"brush":"graphite","tip":"flat","touch":"classic"}),
            json!({"brush":"graphite","tip":"fine","touch":"classic"}),
            json!({"brush":"graphite","water":0.5}),
            json!({"brush":"graphite","grain":1.1}),
            json!({"brush":"graphite","pressure":[0.1]}),
            json!({"brush":"pen","touch":"flick"}),
            json!({"brush":"pen","buildup":true}),
            json!({"brush":"pen","paper":"medium"}),
            json!({"brush":"graphite","paper":"smooth","buildup":false,"touch":"classic"}),
            json!({"brush":"graphite","touch":"classic","buildup":true}),
            json!({"brush":"graphite","pressure":[0.1,0.2],"touch":"gesture"}),
            json!({"brush":"graphite","pressure":[0.1,0.2],"touch":"taper"}),
        ] {
            bad["points"] = json!([[0, 0], [100, 100]]);
            let args = input(json!([{"brush":"graphite","points":[[1,1],[2,2]]},bad]));
            assert!(args.run(&mut c).is_err());
            assert!(c.command_history().is_empty());
        }
        let closed = input(json!([{"brush":"graphite","touch":"flick","closed":true,
            "points":[[5,5],[5,50],[80,20]]}]));
        assert!(closed.run(&mut c).is_err());
        assert!(c.command_history().is_empty());
    }

    #[test]
    fn watercolor_repeats_and_replays_after_save() {
        let mut c = Canvas::new(180, 160, 72, None).unwrap();
        let mut args = input(json!([{
            "brush":"水彩","points":[[50,50],[53,35],[50,20]],
            "width":12,"repeat":{"count":8,"variation":0.4,"seed":38}
        }]));
        let blank = c.render();
        args.preview_only = true;
        let preview = args.run(&mut c).unwrap();
        assert_eq!(preview["stroke_count"], 8);
        assert_eq!(c.render(), blank);
        args.preview_only = false;
        assert_eq!(args.run(&mut c).unwrap()["strokes"], preview["strokes"]);
        let painted = c.render();
        assert_ne!(painted, blank);
        let restored = Canvas::from_project_bytes(&c.to_project_bytes().unwrap()).unwrap();
        assert_eq!(restored.render(), painted);
        c.undo(1).unwrap();
        assert_eq!(c.render(), blank);
        c.redo(1).unwrap();
        assert_eq!(c.render(), painted);
        let png = c
            .encode_with_supersampling(storyseed_core::ExportFormat::Png, None, Some(2))
            .unwrap();
        let decoded = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(decoded.dimensions(), (180, 160));
        assert!(decoded.get_pixel(90, 80)[3] > 0);
        assert_eq!(decoded.get_pixel(0, 0)[3], 0);
    }

    #[test]
    fn water_spreads_and_dilutes_while_grain_varies_the_interior() {
        let stroke = |water: f32, grain: f32| {
            let mut canvas = Canvas::new(200, 100, 72, None).unwrap();
            input(
                json!([{"brush":"watercolor","points":[[10,50],[90,50]],"width":32,
                "water":water,"grain":grain}]),
            )
            .run(&mut canvas)
            .unwrap();
            canvas.render()
        };
        let dry = stroke(0., 0.);
        let wet = stroke(1., 0.);
        let textured = stroke(0., 1.);
        let area = |rgba: &[u8]| rgba.chunks_exact(4).filter(|p| p[3] > 0).count();
        assert!(area(&wet) > area(&dry));
        let row = |rgba: &[u8]| {
            (35..165)
                .map(|x| rgba[(50 * 200 + x) * 4 + 3])
                .collect::<Vec<_>>()
        };
        let dry_row = row(&dry);
        assert!(dry_row.iter().all(|&v| v == dry_row[0]));
        assert!(row(&textured).iter().any(|&v| v != dry_row[0]));
        assert!(
            row(&wet).iter().map(|&v| v as u32).sum::<u32>()
                < dry_row.iter().map(|&v| v as u32).sum::<u32>()
        );
    }

    #[test]
    fn watercolor_clips_to_the_page_and_leaves_existing_marks_alone() {
        let mut c = Canvas::new(80, 80, 72, None).unwrap();
        input(json!([{"brush":"pen","points":[[5,75],[95,75]]}]))
            .run(&mut c)
            .unwrap();
        let before = c.render();
        let args = input(json!([{"brush":"watercolor","points":[[0,0],[100,0]],"width":20}]));
        args.run(&mut c).unwrap();
        let after = c.render();
        assert!(after[3] > 0 && after[79 * 4 + 3] > 0);
        assert_eq!(after[80 * 25 * 4..], before[80 * 25 * 4..]);
        args.run(&mut c).unwrap();
        assert!(c.render()[3] > after[3]);
    }

    #[test]
    fn natural_outlines_interpolate_points_and_keep_selected_corners() {
        let vertices = |args: CurvesArgs| {
            let cmd = args.strokes[0]
                .command([1., 1.], [100., 100.], 1., 100., Light::None)
                .unwrap();
            let DrawCommand::FillPath { vertices, .. } = cmd else {
                panic!("expected fill")
            };
            vertices
        };
        // Unequal lower chords distinguish the two tangent rules.
        let mut shape = json!({"brush":"fill","points":[[10,50],[50,10],[90,50],[28,83]]});
        let bounded = vertices(input(json!([shape])));
        shape["curve"] = json!("natural");
        let rounded = vertices(input(json!([shape])));
        assert!(rounded.iter().any(|p| p.x == 50. && p.y == 10.));
        assert_eq!(rounded.first().unwrap().x, rounded.last().unwrap().x);
        assert_eq!(rounded.first().unwrap().y, rounded.last().unwrap().y);
        assert!(bounded
            .iter()
            .zip(&rounded)
            .any(|(a, b)| (a.x - b.x).abs() > 0.1));
        shape["corners"] = json!([2]);
        shape.as_object_mut().unwrap().remove("curve");
        let sharp = vertices(input(json!([shape])));
        let k = sharp.iter().position(|p| p.x == 50. && p.y == 10.).unwrap();
        assert!(sharp[k - 1].y > rounded[k - 1].y + 1.);
        assert!(sharp[k + 1].y > rounded[k + 1].y + 1.);
    }

    #[test]
    fn natural_handles_stay_on_page_and_support_uneven_distances() {
        let points = [
            [0., 0.],
            [0., 95.],
            [0.001, 95.001],
            [99., 100.],
            [100., 0.],
        ];
        let path = sample_curve(
            &points,
            true,
            None,
            false,
            Some(&Contour {
                size: [100., 100.],
                sharp: vec![false; 5],
            }),
        );
        assert!(path
            .iter()
            .all(|p| (0.0..=100.).contains(&p.x) && (0.0..=100.).contains(&p.y)));
        for [x, y] in points {
            assert!(path.iter().any(|p| p.x == x && p.y == y));
        }
    }

    #[test]
    fn fur_direction_pressure_and_seed() {
        let render = |side: &str, seed: u32, pressure: f32| {
            let mut canvas = Canvas::new(150, 100, 72, None).unwrap();
            input(
                json!([{"brush":"fur","points":[[20,50],[80,50]],"side":side,
                "strands":50,"seed":seed,"width":16,"pressure":[pressure,pressure]}]),
            )
            .run(&mut canvas)
            .unwrap();
            canvas.render()
        };
        let left = render("left", 42, 1.);
        let right = render("right", 42, 1.);
        // The root has finite width. Check direction outside its two-pixel margin.
        let above = 150 * 48 * 4;
        let below = 150 * 52 * 4;
        assert!(left[..above].iter().any(|&v| v > 0));
        assert!(left[below..].iter().all(|&v| v == 0));
        assert!(right[..above].iter().all(|&v| v == 0));
        assert!(right[below..].iter().any(|&v| v > 0));
        assert_eq!(left, render("left", 42, 1.));
        assert_ne!(left, render("left", 43, 1.));
        assert!(render("left", 42, 0.).iter().all(|&v| v == 0));
    }

    #[test]
    fn repeated_fur_replays_and_exports() {
        let mut canvas = Canvas::new(160, 120, 72, None).unwrap();
        let blank = canvas.render();
        let mut args = input(json!([{"brush":"毛发","points":[[0,25],[50,10],[95,25]],
            "width":14,"strands":46,"repeat":{"count":3,"step":[0,30]}}]));
        args.preview_only = true;
        let preview = args.run(&mut canvas).unwrap();
        assert_eq!(preview["strand_count"], 138);
        assert_eq!(preview["stroke_count"], 3);
        assert_eq!(blank, canvas.render());
        args.preview_only = false;
        assert_eq!(
            args.run(&mut canvas).unwrap()["strokes"],
            preview["strokes"]
        );
        let painted = canvas.render();
        assert_ne!(blank, painted);
        let restored = Canvas::from_project_bytes(&canvas.to_project_bytes().unwrap()).unwrap();
        assert_eq!(painted, restored.render());
        canvas.undo(1).unwrap();
        assert_eq!(blank, canvas.render());
        canvas.redo(1).unwrap();
        assert_eq!(painted, canvas.render());
        let png = canvas
            .encode_with_supersampling(storyseed_core::ExportFormat::Png, None, Some(2))
            .unwrap();
        let result = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(result.dimensions(), (160, 120));
        assert!(result.pixels().any(|p| p[3] > 0));
    }

    #[test]
    fn light_moves_highlights_and_shadows_in_opposite_directions() {
        let render = |light: &str, gloss: f32, shadow: bool| {
            let mut canvas = Canvas::new(100, 100, 72, None).unwrap();
            input(
                json!([{"points":[[50,20],[80,50],[50,80],[20,50]], "brush":"fill",
                "curve":"natural","color":"#804020","light":light,"gloss":gloss,"shadow":shadow}]),
            )
            .run(&mut canvas)
            .unwrap();
            canvas.render()
        };
        let left = render("left", 1., true);
        let right = render("右", 1., true);
        let matte = render("left", 0., false);
        let at = |x: usize| (50 * 100 + x) * 4;
        assert!(left[at(34)] > right[at(34)]);
        assert!(left[at(65)] < right[at(65)]);
        let peak = |pixels: &[u8]| (20..80).max_by_key(|&x| pixels[at(x) + 2]).unwrap();
        assert!(peak(&left) < 50 && peak(&right) > 50);
        assert!(left[at(peak(&left)) + 2] > matte[at(peak(&left)) + 2] + 60);
        assert!(left[at(83) + 3] > 30 && left[at(16) + 3] == 0);
        assert!(right[at(16) + 3] > 30 && right[at(83) + 3] == 0);
        assert_eq!(matte[at(83) + 3], 0);
    }

    #[test]
    fn concave_light_preserves_opacity_and_unlit_overrides() {
        let mut c = Canvas::new(100, 100, 72, None).unwrap();
        let mut args = input(json!([
            {"brush":"fill","corners":[1,2,3,4,5,6],"points":[[0,0],[60,0],[60,30],[30,30],[30,90],[0,90]],"opacity":0.5},
            {"brush":"fill","light":"none","points":[[80,5],[95,20],[80,35],[65,20]],"color":"#113355"},
            {"brush":"pen","points":[[65,80],[95,80]],"width":3,"color":"#113355"}
        ]));
        args.light = Light::TopLeft;
        args.run(&mut c).unwrap();
        let pixels = c.render();
        let at = |x: usize, y: usize| (100 * y + x) * 4;
        assert_eq!(pixels[at(20, 60) + 3], 128);
        assert_eq!(pixels[at(48, 65) + 3], 0);
        for i in [at(80, 20), at(80, 80)] {
            assert_eq!(&pixels[i..i + 4], &[17, 51, 85, 255]);
        }
    }

    #[test]
    fn lit_copies_keep_page_light_and_replay() {
        let mut c = Canvas::new(180, 100, 72, None).unwrap();
        let blank = c.render();
        let mut args: CurvesArgs = serde_json::from_value(json!({
            "composition_id":"test","units":"px","light":"left","preview_only":true,
            "strokes":[{"brush":"fill","points":[[45,20],[75,50],[45,80],[15,50]],"color":"#bb6677",
                "repeat":{"count":2,"center":[90,50]}}]
        }))
        .unwrap();
        let preview = args.run(&mut c).unwrap();
        assert_eq!(preview["stroke_count"], 2);
        assert_eq!(c.render(), blank);
        args.preview_only = false;
        assert_eq!(args.run(&mut c).unwrap()["strokes"], preview["strokes"]);
        let painted = c.render();
        let check = |pixels: &[u8]| {
            for x in [45, 135] {
                let i = (50 * 180 + x) * 4;
                assert!(pixels[i - 60] > pixels[i + 60]);
            }
        };
        check(&painted);
        let restored = Canvas::from_project_bytes(&c.to_project_bytes().unwrap()).unwrap();
        assert_eq!(painted, restored.render());
        c.undo(1).unwrap();
        assert_eq!(blank, c.render());
        c.redo(1).unwrap();
        assert_eq!(painted, c.render());
        let png = c
            .encode_with_supersampling(storyseed_core::ExportFormat::Png, None, Some(2))
            .unwrap();
        check(&image::load_from_memory(&png).unwrap().to_rgba8());
    }

    #[test]
    fn relief_has_no_seams_near_the_bounds() {
        let mut c = Canvas::new(256, 256, 72, None).unwrap();
        input(
            json!([{"brush":"fill","points":[[0,0],[100,0],[100,100],[0,100]],
            "light":"bottom","color":"#AAAAAA","gloss":0,"corners":[1,2,3,4]}]),
        )
        .run(&mut c)
        .unwrap();
        let pixels = c.render();
        let column: Vec<_> = (0..256).map(|y| pixels[(256 * y + 128) * 4]).collect();
        assert!(column.windows(2).all(|pair| pair[0].abs_diff(pair[1]) <= 8));
    }

    #[test]
    fn validation_is_atomic() {
        let mut canvas = Canvas::new(100, 100, 72, None).unwrap();
        let original = canvas.render();
        for invalid in [
            json!({"points":[[0,10],[20,30]],"light":"left"}),
            json!({"brush":"fill","points":[[0,0],[0,20],[30,10]],"shadow":true}),
            json!({"brush":"fill","points":[[0,0],[0,20],[30,10]],"light":"left","gloss":1.1}),
            json!({"points":[[10,40],[40,20]],"corners":[0]}),
            json!({"points":[[10,40],[40,20]],"corners":[3]}),
            json!({"points":[[10,40],[40,20]],"curve":"bounded","corners":[1]}),
            json!({"points":[[10,40],[40,20]],"brush":"fur","strands":513}),
            json!({"points":[[10,40],[40,20]],"brush":"pen","side":"left"}),
            json!({"brush":"watercolor","points":[[0,0],[10,10]],"water":1.1}),
            json!({"brush":"watercolor","points":[[0,0],[10,10]],"grain":-0.2}),
            json!({"brush":"wash","points":[[0,0],[10,10]],"water":0.3}),
            json!({"points":[[0,0],[101,2]]}),
            json!({"points":[[0,1],[2,3]],"pressure":[1]}),
            json!({"points":[[1,1],[2,2]],"brush":"fill"}),
        ] {
            let e = input(json!([{"points":[[0,1],[3,2]]},invalid]))
                .run(&mut canvas)
                .unwrap_err();
            assert!(e.to_string().starts_with("stroke 2:"));
            assert_eq!(canvas.render(), original);
        }
    }
}
