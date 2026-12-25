//! Interpolate contour waypoints before sampling, or transform a sampled path in pixel space.
use super::{smooth, DrawCommand, Point, Stroke};
use anyhow::{ensure, Result};
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

type XY = [f32; 2];

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Repeat {
    /// Total copies including the first, 2..128.
    pub count: u16,
    /// Radial placement around [x,y]. Defaults to the first point.
    center: Option<XY>,
    /// Offset [dx,dy] between copies for a row. Excludes center, along and to.
    step: Option<XY>,
    /// Guide waypoints. Places stroke starts at equal distances along the curve.
    along: Option<Vec<XY>>,
    /// Last stroke's waypoints, matching points in order and count. Draw both
    /// boundaries and interpolate between them. Excludes center, step and along.
    to: Option<Vec<XY>>,
    /// Only with to. -1 crowds near the first stroke, 1 near the last, 0 even.
    #[serde(default)]
    bias: f32,
    /// Rotate with the guide relative to its initial direction. Only with along.
    #[serde(default)]
    follow: bool,
    /// 0 (default) to 1. With to, varies spacing only. Otherwise varies size and angle.
    #[serde(default)]
    variation: f32,
    /// Reproducible variation. Use the same seed to align layered strokes.
    #[serde(default)]
    seed: u32,
}

fn path(command: &DrawCommand) -> &[Point] {
    match command {
        DrawCommand::CurveStroke { points, .. }
        | DrawCommand::Graphite { points, .. }
        | DrawCommand::GraphiteSmudge { points, .. }
        | DrawCommand::GraphiteLift { points, .. }
        | DrawCommand::Watercolor { points, .. }
        | DrawCommand::Fur { points, .. } => points,
        DrawCommand::FillPath { vertices, .. } | DrawCommand::LitFill { vertices, .. } => vertices,
        _ => unreachable!("freehand produces only curves or fills"),
    }
}

pub(super) fn anchors(command: &DrawCommand) -> Value {
    let points = path(command);
    let a = points[0];
    let b = points[points.len() - 1];
    json!({"start":[a.x,a.y],"end":[b.x,b.y]})
}

struct Placement {
    start: XY,
    angle: f32,
}

fn rotate([x, y]: XY, angle: f32) -> XY {
    let (sin, cos) = angle.sin_cos();
    [cos * x - sin * y, sin * x + cos * y]
}

fn offset(a: XY, b: XY) -> XY {
    [a[0] - b[0], a[1] - b[1]]
}
fn add(a: XY, b: XY) -> XY {
    [a[0] + b[0], a[1] + b[1]]
}

// Use one running distance along the guide. Unevenly spaced waypoints should
// not create clusters of marks.
fn along_guide(points: &[XY], count: usize, follow: bool) -> Result<Vec<Placement>> {
    ensure!(
        (2..=256).contains(&points.len()),
        "along needs 2 to 256 points"
    );
    ensure!(
        points.windows(2).all(|p| p[0] != p[1]),
        "remove duplicate adjacent guide points"
    );
    let path = smooth(points, false, None, false);
    let mut distance = vec![0.];
    for pair in path.windows(2) {
        let length = (pair[1].x - pair[0].x).hypot(pair[1].y - pair[0].y);
        distance.push(distance.last().unwrap() + length);
    }
    let total = *distance.last().unwrap();
    ensure!(total >= 0.01, "use a longer guide");
    let mut result = Vec::with_capacity(count);
    let mut initial = 0.;
    for i in 0..count {
        let target = total * (i as f32 / (count - 1) as f32);
        let j = distance.partition_point(|&d| d < target).max(1);
        let j = if i == 0 {
            distance.partition_point(|&d| d == 0.)
        } else {
            j
        };
        let t = (target - distance[j - 1]) / (distance[j] - distance[j - 1]);
        let (a, b) = (path[j - 1], path[j]);
        let (x, y) = (b.x - a.x, b.y - a.y);
        let angle = y.atan2(x);
        if i == 0 {
            initial = angle;
        }
        result.push(Placement {
            start: [a.x + t * x, a.y + t * y],
            angle: if follow { angle - initial } else { 0. },
        });
    }
    Ok(result)
}

fn noise(state: &mut u32) -> f32 {
    *state = state.wrapping_mul(1664525).wrapping_add(1013904223);
    (*state >> 8) as f32 / 8388608. - 1.
}

fn report(batch: &[DrawCommand]) -> Value {
    let mut info = anchors(&batch[0]);
    info["count"] = json!(batch.len());
    info["last"] = anchors(batch.last().unwrap());
    info
}

const SAMPLE_LIMIT: usize = 1_000_000;

impl Repeat {
    fn validate(&self) -> Result<()> {
        let n = self.count as usize;
        ensure!(
            (2..=128).contains(&n),
            "repeat.count must be 2 to 128 including the first stroke"
        );
        ensure!(
            self.center.is_some() as u8
                + self.step.is_some() as u8
                + self.along.is_some() as u8
                + self.to.is_some() as u8
                <= 1,
            "choose only one of center, step, along or to"
        );
        ensure!(
            !self.follow || self.along.is_some(),
            "follow requires along"
        );
        ensure!(
            (0.0..=1.).contains(&self.variation),
            "variation must be 0 to 1"
        );
        ensure!((-1.0..=1.).contains(&self.bias), "bias must be -1 to 1");
        ensure!(self.to.is_some() || self.bias == 0., "bias requires to");
        Ok(())
    }

    // Jitter by less than half a slot, then warp monotonically. The order of
    // the fractions survives even maximal variation and both guides stay fixed.
    fn fractions(&self) -> impl Iterator<Item = f32> + '_ {
        let mut state = self.seed;
        let last = self.count - 1;
        (0..=last).map(move |i| {
            if i == 0 || i == last {
                return if i == 0 { 0. } else { 1. };
            }
            let t = (i as f32 + 0.42 * self.variation * noise(&mut state)) / last as f32;
            t + 0.9 * self.bias * t * (1. - t)
        })
    }

    pub(super) fn expand(
        &self,
        stroke: &Stroke,
        scale: XY,
        limit: XY,
        samples: &mut usize,
        commands: &mut Vec<DrawCommand>,
        build: impl Fn(&Stroke) -> Result<DrawCommand>,
    ) -> Result<Value> {
        self.validate()?;
        let start = commands.len();
        let vary = |s: &Stroke, cmd: &mut DrawCommand, i: usize| {
            if let DrawCommand::Graphite { points, .. } = cmd {
                s.vary_hand(points, scale, limit, i as u32);
            }
        };
        let Some(to) = &self.to else {
            let size = [scale[0] * limit[0], scale[1] * limit[1]];
            self.transform(build(stroke)?, scale, size, samples, commands)?;
            for (i, cmd) in commands[start..].iter_mut().enumerate() {
                vary(stroke, cmd, i);
            }
            return Ok(report(&commands[start..]));
        };
        ensure!(
            to.len() == stroke.points.len(),
            "repeat.to needs one point per stroke waypoint"
        );
        let mut copy = stroke.clone();
        for (i, t) in self.fractions().enumerate() {
            for ((p, &a), &b) in copy.points.iter_mut().zip(&stroke.points).zip(to) {
                *p = if t == 1. {
                    b
                } else {
                    add(a, offset(b, a).map(|v| t * v))
                };
            }
            // Re-sample each new contour so pressure, corners and hand motion
            // follow its own length, even when the two guides differ in size.
            let mut command = build(&copy).map_err(|e| anyhow::anyhow!("copy {}: {e}", i + 1))?;
            *samples += path(&command).len();
            ensure!(
                *samples <= SAMPLE_LIMIT,
                "too many repeated samples; reduce count or waypoints"
            );
            vary(&copy, &mut command, i);
            commands.push(command);
        }
        Ok(report(&commands[start..]))
    }

    fn placements(&self, origin: XY, scale: XY, size: XY) -> Result<Vec<Placement>> {
        let n = self.count as usize;
        let pixels = |[x, y]: XY| [x * scale[0], y * scale[1]];
        let on_page = |p: XY| (0..2).all(|k| (0.0..=size[k] + 0.001).contains(&p[k]));
        if let Some(guide) = &self.along {
            let points: Vec<_> = guide.iter().copied().map(pixels).collect();
            ensure!(
                points.iter().copied().all(on_page),
                "keep guide points on the page"
            );
            return along_guide(&points, n, self.follow);
        }
        if let Some(step) = self.step {
            let delta = pixels(step);
            ensure!(
                delta != [0., 0.],
                "step must move copies; omit it for radial placement"
            );
            return Ok((0..n)
                .map(|i| Placement {
                    start: add(origin, delta.map(|v| v * i as f32)),
                    angle: 0.,
                })
                .collect());
        }
        let pivot = self.center.map(pixels).unwrap_or(origin);
        ensure!(on_page(pivot), "keep center on the page");
        Ok((0..n)
            .map(|i| {
                let angle = std::f32::consts::TAU * i as f32 / n as f32;
                Placement {
                    start: add(pivot, rotate(offset(origin, pivot), angle)),
                    angle,
                }
            })
            .collect())
    }

    fn transform(
        &self,
        template: DrawCommand,
        scale: XY,
        size: XY,
        samples: &mut usize,
        commands: &mut Vec<DrawCommand>,
    ) -> Result<()> {
        let first = path(&template)[0];
        let origin = [first.x, first.y];
        let placements = self.placements(origin, scale, size)?;
        *samples += path(&template).len() * placements.len();
        ensure!(
            *samples <= SAMPLE_LIMIT,
            "too many repeated samples; reduce count or waypoints"
        );
        let mut state = self.seed;
        for (i, placement) in placements.into_iter().enumerate() {
            let variation = if i == 0 { 0. } else { self.variation };
            let factor = 1. + noise(&mut state) * 0.28 * variation;
            let angle = placement.angle + noise(&mut state) * 0.25 * variation;
            let mut copy = template.clone();
            let points = match &mut copy {
                DrawCommand::Fur { points, length, .. } => {
                    *length *= factor;
                    ensure!(*length <= 1024., "reduce width or variation");
                    points
                }
                DrawCommand::Graphite { points, radius, .. }
                | DrawCommand::GraphiteSmudge { points, radius, .. }
                | DrawCommand::GraphiteLift { points, radius, .. }
                | DrawCommand::Watercolor { points, radius, .. } => {
                    *radius *= factor;
                    ensure!(*radius <= 512., "reduce width or variation");
                    points
                }
                DrawCommand::CurveStroke { points, brush } => {
                    brush.size *= factor;
                    ensure!(brush.size <= 512., "reduce width or variation");
                    points
                }
                DrawCommand::FillPath { vertices, .. } | DrawCommand::LitFill { vertices, .. } => {
                    vertices
                }
                _ => unreachable!(),
            };
            for p in points {
                let v = offset([p.x, p.y], origin);
                let q = add(placement.start, rotate(v.map(|a| a * factor), angle));
                ensure!(
                    (0..2).all(|k| (-0.001..=size[k] + 0.001).contains(&q[k])),
                    "copy {} leaves the page; shorten the stroke or adjust placement",
                    i + 1
                );
                p.x = q[0].clamp(0., size[0]);
                p.y = q[1].clamp(0., size[1]);
            }
            commands.push(copy);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::freehand::CurvesArgs;
    use storyseed_core::Canvas;
    use serde_json::json;

    fn input(repeat: Value) -> CurvesArgs {
        serde_json::from_value(json!({"composition_id":"test","strokes":[
            {"points":[[50,50],[50,30]],"width":4,"repeat":repeat}
        ]}))
        .unwrap()
    }

    #[test]
    fn contours_keep_both_guides_and_order_at_extreme_bias() {
        for bias in [-1., 0., 1.] {
            for count in [2, 3, 16, 128] {
                for seed in [0, 15, u32::MAX] {
                    let args = input(json!({"to":[[60,50],[90,10]], "bias":bias,
                        "variation":1, "count":count,"seed":seed}));
                    let repeat = args.strokes[0].repeat.as_ref().unwrap();
                    let t: Vec<_> = repeat.fractions().collect();
                    assert_eq!(t.len(), count);
                    assert_eq!((t[0], t[count - 1]), (0., 1.));
                    assert!(t.windows(2).all(|w| w[0] < w[1]));
                }
            }
        }
    }

    #[test]
    fn contour_interpolation_matches_individual_graphite_commands() {
        let mut c = Canvas::new(240, 120, 72, None).unwrap();
        let mut stroke = json!({"brush":"graphite","points":[[10,15],[20,20],[30,10]],
            "corners":[2],"pressure":[0.1,0.83,0.17],"width":3});
        let mut group = stroke.clone();
        group["repeat"] = json!({"count":3,"to":[[10,80],[50,60],[90,80]]});
        let args = |strokes: Value| {
            serde_json::from_value::<CurvesArgs>(json!({"composition_id":"test","strokes":strokes}))
                .unwrap()
        };
        let info = args(json!([group])).run(&mut c).unwrap();
        assert_eq!(info["stroke_count"], 3);
        assert_eq!(info["strokes"][0]["command_range"], json!([1, 3]));
        let reference = c.render();
        c.undo(1).unwrap();
        let mut individual = vec![stroke.clone()];
        stroke["points"] = json!([[10, 47.5], [35, 40], [60, 45]]);
        individual.push(stroke.clone());
        stroke["points"] = json!([[10, 80], [50, 60], [90, 80]]);
        individual.push(stroke);
        args(json!(individual)).run(&mut c).unwrap();
        assert_eq!(reference, c.render());
    }

    #[test]
    fn bias_concentrates_toward_requested_guide() {
        for (bias, expected) in [(-1., 0.275), (0., 0.5), (1., 0.725)] {
            let args = input(json!({"to":[[80,40],[70,20]],"count":3,"bias":bias}));
            let r = args.strokes[0].repeat.as_ref().unwrap();
            assert!((r.fractions().nth(1).unwrap() - expected).abs() < 1e-6);
        }
    }

    #[test]
    fn contour_variation_replays_with_length_dependent_motion() {
        let mut c = Canvas::new(370, 155, 72, None).unwrap();
        let blank = c.render();
        let mut args: CurvesArgs = serde_json::from_value(json!({"composition_id":"test",
            "units":"px","strokes":[{"brush":"graphite","points":[[40,15],[65,20],[88,30]],
            "flow":0.65,"corners":[2],"touch":"gesture","repeat":{"count":11,"variation":1,
            "seed":1,"to":[[8,140],[200,80],[350,115]]}}]}))
        .unwrap();
        args.preview_only = true;
        let preview = args.run(&mut c).unwrap();
        assert_eq!(blank, c.render());
        args.preview_only = false;
        let report = args.run(&mut c).unwrap();
        assert_eq!(preview["strokes"], report["strokes"]);
        assert_eq!(report["strokes"][0]["last"]["end"], json!([350., 115.]));
        let expected = c.render();
        let restored = Canvas::from_project_bytes(&c.to_project_bytes().unwrap()).unwrap();
        assert_eq!(expected, restored.render());
        c.undo(1).unwrap();
        assert_eq!(blank, c.render());
        c.redo(1).unwrap();
        assert_eq!(expected, c.render());
        c.undo(1).unwrap();
        args.run(&mut c).unwrap();
        assert_eq!(expected, c.render());
        c.undo(1).unwrap();
        args.strokes[0].repeat.as_mut().unwrap().seed = 99;
        args.run(&mut c).unwrap();
        assert_ne!(expected, c.render());
    }

    #[test]
    fn interpolated_paths_share_the_batch_sample_limit() {
        let args = input(json!({"count":3,"to":[[40,30],[80,10]]}));
        let stroke = &args.strokes[0];
        let mut samples = SAMPLE_LIMIT - 1;
        let mut commands = Vec::new();
        let build =
            |s: &Stroke| s.command([1., 1.], [100., 100.], 1., 100., super::super::Light::None);
        let err = stroke
            .repeat
            .as_ref()
            .unwrap()
            .expand(
                stroke,
                [1., 1.],
                [100., 100.],
                &mut samples,
                &mut commands,
                build,
            )
            .unwrap_err();
        assert!(err.to_string().contains("too many repeated samples"));
        assert!(commands.is_empty());
    }

    #[test]
    fn rotation_preserves_pixel_length_and_stroke_origin() {
        let mut c = Canvas::new(200, 100, 72, None).unwrap();
        let result = input(json!({"count":4})).run(&mut c).unwrap();
        assert_eq!(result["stroke_count"], 4);
        let last = &result["strokes"][0]["last"];
        assert_eq!(last["start"], json!([100.0, 50.0]));
        assert!((last["end"][0].as_f64().unwrap() - 80.).abs() < 0.001);
        assert!((last["end"][1].as_f64().unwrap() - 50.).abs() < 0.001);
        let p = c.render();
        for (x, y) in [(100, 40), (110, 50), (100, 60), (90, 50)] {
            assert!(p[(y * 200 + x) * 4 + 3] > 0);
        }
    }

    #[test]
    fn uneven_guide_uses_arc_length_and_optional_tangent() {
        let path = along_guide(&[[1., 10.], [4., 10.], [51., 10.]], 6, false).unwrap();
        for (i, p) in path.iter().enumerate() {
            assert!((p.start[0] - 1. - 10. * i as f32).abs() < 0.001);
            assert_eq!(p.angle, 0.);
        }
        let bend = along_guide(&[[0., 0.], [10., 0.], [10., 20.]], 5, true).unwrap();
        assert!((bend.last().unwrap().angle - std::f32::consts::FRAC_PI_2).abs() < 0.001);
    }

    #[test]
    fn rows_and_fill_in_pixel_units() {
        let mut c = Canvas::new(200, 100, 72, None).unwrap();
        let args:CurvesArgs=serde_json::from_value(json!({"composition_id":"test","units":"px","strokes":[
            {"brush":"fill","points":[[20,20],[25,25],[20,30],[15,25]],"repeat":{"count":3,"step":[60,0]}}
        ]})).unwrap();
        let report = args.run(&mut c).unwrap();
        assert_eq!(report["strokes"][0]["last"]["start"], json!([140.0, 20.0]));
        let pixels = c.render();
        for x in [20, 80, 140] {
            assert_eq!(pixels[(25 * 200 + x) * 4 + 3], 255);
        }
    }

    #[test]
    fn preview_and_seeded_replay_match() {
        let mut c = Canvas::new(140, 140, 72, None).unwrap();
        let before = c.render();
        let mut args = input(json!({"count":10,"variation":0.9,"seed":3,"center":[50,55]}));
        args.preview_only = true;
        let report = args.run(&mut c).unwrap();
        assert_eq!(c.render(), before);
        args.preview_only = false;
        assert_eq!(args.run(&mut c).unwrap()["strokes"], report["strokes"]);
        let painted = c.render();
        c.undo(1).unwrap();
        assert_eq!(before, c.render());
        c.redo(1).unwrap();
        assert_eq!(painted, c.render());
        c.undo(1).unwrap();
        args.run(&mut c).unwrap();
        assert_eq!(painted, c.render());
        c.undo(1).unwrap();
        input(json!({"count":10,"variation":0.9,"seed":4,"center":[50,55]}))
            .run(&mut c)
            .unwrap();
        assert_ne!(painted, c.render());
    }

    #[test]
    fn invalid_repetitions_leave_no_partial_marks() {
        let mut c = Canvas::new(100, 100, 72, None).unwrap();
        let before = c.to_project_bytes().unwrap();
        for r in [
            json!({"count":1}),
            json!({"count":3,"to":[[50,30],[50,50]]}),
            json!({"count":3,"to":[[0,0],[100,102]]}),
            json!({"count":3,"to":[[0,0]]}),
            json!({"count":3,"bias":0.5}),
            json!({"count":3,"bias":-1.1,"to":[[10,10],[20,20]]}),
            json!({"count":3,"to":[[10,10],[20,20]],"step":[0,1]}),
            json!({"count":129}),
            json!({"count":4,"step":[20,0]}),
            json!({"count":3,"step":[0,1],"center":[1,1]}),
            json!({"count":3,"follow":true}),
            json!({"count":3,"variation":2}),
            json!({"count":3,"along":[[1,1],[1,1]]}),
        ] {
            let err = input(r).run(&mut c).unwrap_err();
            assert!(err.to_string().starts_with("stroke 1:"), "{err}");
            assert_eq!(before, c.to_project_bytes().unwrap());
        }
    }
}
