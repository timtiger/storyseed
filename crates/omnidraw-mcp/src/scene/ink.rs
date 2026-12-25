//! Projected convex silhouettes and visible pen segments in canvas pixels.
use super::{DrawCommand, Shape, XY};
use rmcp::schemars::{self, JsonSchema};
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, JsonSchema, Default)]
#[serde(rename_all = "snake_case")]
pub(super) enum Style {
    #[default]
    #[serde(alias = "填色")]
    Fill,
    #[serde(alias = "线稿")]
    Ink,
    #[serde(alias = "排线")]
    Hatch,
}

fn cross(a: XY, b: XY, p: XY) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

fn hull(mut points: Vec<XY>) -> Vec<XY> {
    points.sort_by(|a, b| a.partial_cmp(b).unwrap());
    points.dedup();
    let mut outline = Vec::new();
    for _ in 0..2 {
        let start = outline.len();
        for &p in &points {
            while outline.len() >= start + 2 {
                let n = outline.len();
                if cross(outline[n - 2], outline[n - 1], p) > 0. {
                    break;
                }
                outline.pop();
            }
            outline.push(p);
        }
        outline.pop();
        points.reverse();
    }
    outline
}

fn edges(poly: &[XY]) -> impl Iterator<Item = (XY, XY)> + '_ {
    poly.iter()
        .copied()
        .zip(poly.iter().copied().cycle().skip(1))
}

// Intersect the segment's parameter interval with each interior half-plane.
fn inside(a: XY, b: XY, poly: &[XY]) -> Option<(f64, f64)> {
    if poly.len() < 3 {
        return None;
    }
    let (mut lo, mut hi) = (0_f64, 1_f64);
    for (p, q) in edges(poly) {
        let u = cross(p, q, a);
        let v = cross(p, q, b);
        if u < 0. && v < 0. {
            return None;
        }
        if u < 0. {
            lo = lo.max(u / (u - v));
        }
        if v < 0. {
            hi = hi.min(u / (u - v));
        }
        if hi <= lo {
            return None;
        }
    }
    Some((lo, hi))
}

fn along(a: XY, b: XY, t: f64) -> XY {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

pub(super) struct Pen {
    pub color: String,
    pub width: f32,
    pub style: Style,
}

impl Pen {
    pub fn outline(shape: Shape, points: &[XY]) -> Vec<XY> {
        if shape == Shape::Ellipse {
            // Start at the screen's upper left to keep the same winding as hull().
            let [x, y] = points[2];
            let rx = (points[1][0] - x) / 2.;
            let ry = (points[1][1] - y) / 2.;
            return (0..96)
                .map(|i| {
                    let (s, c) = (std::f64::consts::TAU * i as f64 / 96.).sin_cos();
                    [x + rx * (1. + c), y + ry * (1. + s)]
                })
                .collect();
        }
        hull(points.to_vec())
    }

    pub fn draw(
        &self,
        shape: Shape,
        points: &[XY],
        side: f64,
        layers: &[Vec<XY>],
        commands: &mut Vec<DrawCommand>,
    ) {
        let outline = &layers[0];
        let mut segment = |a: XY, b: XY, thin: bool| {
            let mut visible = vec![(0_f64, 1_f64)];
            for mask in &layers[1..] {
                if let Some((start, end)) = inside(a, b, mask) {
                    let mut next = Vec::new();
                    for (l, r) in visible {
                        if l < start {
                            next.push((l, r.min(start)));
                        }
                        if r > end {
                            next.push((l.max(end), r));
                        }
                    }
                    visible = next;
                    if visible.is_empty() {
                        return;
                    }
                }
            }
            for (l, r) in visible {
                let [x1, y1] = along(a, b, l);
                let [x2, y2] = along(a, b, r);
                if (x2 - x1).hypot(y2 - y1) < 0.001 {
                    continue;
                }
                commands.push(DrawCommand::Line {
                    x1: x1 as f32,
                    y1: y1 as f32,
                    x2: x2 as f32,
                    y2: y2 as f32,
                    width: if thin { self.width * 0.55 } else { self.width },
                    color: self.color.clone(),
                    opacity: if thin { 0.65 } else { 1. },
                });
            }
        };
        if self.style == Style::Hatch && outline.len() >= 3 {
            // Parallel strokes are confined to the lower-right part of the shape.
            let range = |sign: f64| {
                outline
                    .iter()
                    .map(|[x, y]| x + sign * y)
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, r), v| {
                        (l.min(v), r.max(v))
                    })
            };
            let (lo, hi) = range(1.);
            let (left, right) = range(-1.);
            let mut t = hi;
            let step = (self.width as f64 * 4.).max((hi - lo) / 120.).max(3.);
            while t > lo + (hi - lo) * 0.57 {
                let point = |s: f64| [(t + s) / 2., (t - s) / 2.];
                let (a, b) = (point(left), point(right));
                if let Some((l, r)) = inside(a, b, outline) {
                    segment(along(a, b, l), along(a, b, r), true);
                }
                t -= step * (1. + (hi - t) / (hi - lo));
            }
        }
        for (a, b) in edges(outline) {
            segment(a, b, false);
        }
        if shape == Shape::Box {
            let joint = if side > 0. { 7 } else { 6 };
            for axis in [1, 2, 4] {
                segment(points[joint], points[joint ^ axis], false);
            }
        }
        if shape == Shape::Cylinder {
            // Draw the front half of the rim. The back half is already in the hull.
            for i in (0..points.len()).step_by(2) {
                let j = (i + 2) % points.len();
                if cross(points[i], points[j], points[j + 1]) > 0. {
                    segment(points[i + 1], points[j + 1], false);
                }
            }
        }
    }
}
