//! Optional geometric feedback on the expanded strokes, before rasterization.
use super::{DrawCommand, Light, Point, Stroke};
use anyhow::{ensure, Result};
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Check {
    /// Expected number after expanding repeats (1..256).
    count: Option<usize>,
    /// Each end must be on the requested side(s) of its own start, y down.
    direction: Option<Direction>,
    /// Require the same start as stroke 1.
    #[serde(default)]
    shared_start: bool,
    /// Flag sustained crowding in the middle of the strokes.
    #[serde(default)]
    separate: bool,
    /// With separate, suggest replacement points in input units. Up to 16 strokes, 32 points each, no repeats.
    #[serde(default)]
    suggest: bool,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Direction {
    Up,
    Down,
    Left,
    Right,
    UpLeft,
    UpRight,
    DownLeft,
    DownRight,
}

impl Direction {
    fn matches(self, [x, y]: XY, [tx, ty]: XY) -> bool {
        match self {
            Self::Up => ty < y,
            Self::Down => ty > y,
            Self::Left => tx < x,
            Self::Right => tx > x,
            Self::UpLeft => tx < x && ty < y,
            Self::UpRight => tx > x && ty < y,
            Self::DownLeft => tx < x && ty > y,
            Self::DownRight => tx > x && ty > y,
        }
    }
}

type XY = [f32; 2];

struct Line {
    path: [XY; 17],
    radius: f32,
}

// Equal arc length, independent of the number and spacing of input knots.
// Bound the work per pair even for densely sampled repeated curves.
fn sample(cmd: &DrawCommand) -> Result<Line> {
    let DrawCommand::Graphite { points, radius, .. } = cmd else {
        anyhow::bail!("check requires open graphite strokes");
    };
    let xy = |p: &Point| [p.x, p.y];
    let start = xy(&points[0]);
    let end = xy(points.last().unwrap());
    ensure!(start != end, "check requires distinct start and end points");
    let length = |p: &[Point]| (p[1].x - p[0].x).hypot(p[1].y - p[0].y);
    let total: f32 = points.windows(2).map(length).sum();
    let mut path = [end; 17];
    path[0] = start;
    let mut next = 1;
    let mut at = 0.;
    for segment in points.windows(2) {
        let len = length(segment);
        if len == 0. {
            continue;
        }
        while next < 16 && total * (next as f32 / 16.) <= at + len {
            let t = ((total * (next as f32 / 16.) - at) / len).clamp(0., 1.);
            let [x, y] = xy(&segment[0]);
            path[next] = [x + t * (segment[1].x - x), y + t * (segment[1].y - y)];
            next += 1;
        }
        at += len;
    }
    Ok(Line {
        path,
        radius: *radius,
    })
}

fn near([x, y]: XY, a: XY, b: XY, limit2: f32) -> bool {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let (x, y) = (x - a[0], y - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0. {
        ((x * dx + y * dy) / len2).clamp(0., 1.)
    } else {
        0.
    };
    (x - t * dx).powi(2) + (y - t * dy).powi(2) < limit2
}

// Either stroke may be much shorter. Look for a continuous run of five
// samples (a quarter of a stroke), ignoring the common root and brief crossings.
fn crowded(a: &Line, b: &Line) -> bool {
    let limit2 = (1.4 * (a.radius + b.radius)).powi(2);
    let mut run = 0;
    for &p in &a.path[4..=12] {
        if b.path[2..=14]
            .windows(2)
            .any(|s| near(p, s[0], s[1], limit2))
        {
            run += 1;
            if run >= 5 {
                return true;
            }
        } else {
            run = 0;
        }
    }
    false
}

fn conflict(a: &Line, b: &Line) -> bool {
    crowded(a, b) || crowded(b, a)
}

struct Page {
    scale: XY,
    limit: XY,
    unit: f32,
}

impl Page {
    // Rotate in physical page coordinates, then re-sample the *rounded*
    // control points through the same curve builder used for painting.
    fn rotate(&self, stroke: &Stroke, degrees: f32) -> Option<(Value, Line)> {
        let mut candidate = stroke.clone();
        let [cx, cy] = stroke.points[0];
        let (s, c) = degrees.to_radians().sin_cos();
        let round = |x: f32| (x * 100.).round() / 100.;
        for p in &mut candidate.points[1..] {
            let x = (p[0] - cx) * self.scale[0];
            let y = (p[1] - cy) * self.scale[1];
            *p = [
                round(cx + (c * x - s * y) / self.scale[0]),
                round(cy + (s * x + c * y) / self.scale[1]),
            ];
        }
        let short = (self.scale[0] * self.limit[0]).min(self.scale[1] * self.limit[1]);
        let cmd = candidate
            .command(self.scale, self.limit, self.unit, short, Light::None)
            .ok()?;
        // Preserve shortest round-trip decimals (a direct f32 -> Value
        // conversion exposes binary rounding noise to the caller).
        let points = serde_json::to_string(&candidate.points).ok()?;
        Some((serde_json::from_str(&points).ok()?, sample(&cmd).ok()?))
    }
}

impl Check {
    // Greedy, bounded search. Only return a complete set of edits that
    // clears every pair. A failed search never changes the input or canvas.
    fn suggest_points(
        &self,
        strokes: &[Stroke],
        mut lines: Vec<Line>,
        page: Page,
    ) -> Option<Value> {
        let mut edits = Vec::new();
        let mut order: Vec<_> = (0..lines.len()).collect();
        order.sort_by_cached_key(|&i| {
            std::cmp::Reverse(
                lines
                    .iter()
                    .enumerate()
                    .filter(|(j, b)| i != *j && conflict(&lines[i], b))
                    .count(),
            )
        });
        for i in order {
            let clear = |line: &Line| {
                lines
                    .iter()
                    .enumerate()
                    .all(|(j, b)| i == j || !conflict(line, b))
            };
            if clear(&lines[i]) {
                continue;
            }
            // A broad fan can run out of room on one side. Only explore
            // wider rotations when both the root and direction are fixed.
            let steps = if self.shared_start && self.direction.is_some() {
                36
            } else {
                18
            };
            for angle in (1..=steps).flat_map(|k| [k * 2, -k * 2]) {
                let Some((points, line)) = page.rotate(&strokes[i], angle as f32) else {
                    continue;
                };
                if self
                    .direction
                    .is_some_and(|d| !d.matches(line.path[0], line.path[16]))
                {
                    continue;
                }
                // Leave additional clearance when recommending new geometry.
                // A barely passing stroke can still blend with its neighbour.
                let padded = Line {
                    radius: line.radius * 2.,
                    ..line
                };
                if clear(&padded) {
                    lines[i] = line;
                    edits.push(json!({"stroke":i+1,"points":points}));
                    break;
                }
            }
        }
        if lines
            .iter()
            .enumerate()
            .any(|(i, a)| lines[..i].iter().any(|b| conflict(a, b)))
        {
            return None;
        }
        Some(
            json!({"replace_points":edits,"hint":"Replace only these numbered point lists exactly. Keep all other strokes and settings unchanged."}),
        )
    }

    pub(super) fn inspect(
        &self,
        commands: &[DrawCommand],
        strokes: &[Stroke],
        scale: XY,
        limit: XY,
        unit: f32,
    ) -> Result<Value> {
        ensure!(
            strokes.iter().all(|stroke| !stroke.closed),
            "check requires open graphite strokes"
        );
        if self.suggest {
            ensure!(self.separate && strokes.len()<=16 && strokes.iter().all(|s| s.repeat.is_none() && s.points.len()<=32),
                "suggest needs separate:true, at most 16 strokes of up to 32 points each, no repeat");
        }
        ensure!(
            self.count.is_some() || self.direction.is_some() || self.separate || self.shared_start,
            "choose count, direction, separate or shared_start for check"
        );
        let lines = commands.iter().map(sample).collect::<Result<Vec<_>>>()?;
        let mut issues = Vec::new();
        if let Some(n) = self.count {
            ensure!((1..=256).contains(&n), "check.count must be 1..256");
            if n != lines.len() {
                issues.push(json!({"code":"count","expected":n,"hint":"Adjust the number of strokes including repeat copies."}));
            }
        }
        let mut starts = Vec::new();
        let mut ends = Vec::new();
        let mut pairs = Vec::new();
        let mut total = 0;
        for (i, a) in lines.iter().enumerate() {
            let [x, y] = a.path[0];
            let [rx, ry] = lines[0].path[0];
            if self.shared_start && (x - rx).hypot(y - ry) > 0.001 {
                starts.push(i + 1);
            }
            if self
                .direction
                .is_some_and(|d| !d.matches(a.path[0], a.path[16]))
            {
                ends.push(i + 1);
            }
            if self.separate {
                for (j, b) in lines[..i].iter().enumerate() {
                    if conflict(a, b) {
                        total += 1;
                        if pairs.len() < 12 {
                            pairs.push([j + 1, i + 1]);
                        }
                    }
                }
            }
        }
        if !starts.is_empty() {
            issues.push(json!({"code":"shared_start","strokes":starts,"hint":"Copy the first point of stroke 1 to these starts."}));
        }
        if !ends.is_empty() {
            issues.push(json!({"code":"direction","strokes":ends,"expected":self.direction,"hint":"Move these tips relative to their own starts. Right increases x, down increases y."}));
        }
        if total > 0 {
            issues.push(json!({"code":"crowded","pairs":pairs,"pair_count":total,"hint":"Spread these pairs apart earlier. Move intermediate points into distinct arcs, not just the tips. Leave a clear gap wider than a stroke between the middle sections."}));
        }
        let mut result = json!({"ok":issues.is_empty(),"stroke_count":lines.len(),"issues":issues});
        if self.suggest && total > 0 && issues.len() == 1 {
            if let Some(suggestion) =
                self.suggest_points(strokes, lines, Page { scale, limit, unit })
            {
                result["suggestion"] = suggestion;
            }
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::freehand::{Canvas, CurvesArgs};

    fn args(strokes: Value, check: Value) -> CurvesArgs {
        serde_json::from_value(json!({"composition_id":"test","preview_only":true,
            "check":check,"strokes":strokes}))
        .unwrap()
    }

    #[test]
    fn distinguishes_crowding_from_a_crossing_with_uneven_knots() {
        let request = args(
            json!([
                {"brush":"graphite","points":[[5,50],[95,50]],"width":1},
                {"brush":"graphite","points":[[65,51],[62,51],[60,51],[35,51]],"width":1},
                {"brush":"graphite","points":[[50,10],[50,90]],"width":1}
            ]),
            json!({"separate":true}),
        );
        for size in [160, 640, 1280] {
            let mut c = Canvas::new(size, size, 72, None).unwrap();
            let result = request.run(&mut c).unwrap();
            assert_eq!(result["check"]["issues"][0]["pairs"], json!([[1, 2]]));
            assert_eq!(c.command_count(), 0);
        }
    }

    #[test]
    fn repeat_numbers_are_batch_relative_and_feedback_is_advisory() {
        let mut request = args(
            json!([
                {"brush":"graphite","points":[[10,20],[10,10]],"repeat":{"count":3,"step":[10,0]}}
            ]),
            json!({"count":2,"shared_start":true,"direction":"up_right"}),
        );
        let mut c = Canvas::new(200, 100, 72, None).unwrap();
        request.preview_only = false;
        let report = request.run(&mut c).unwrap();
        assert_eq!(report["check"]["stroke_count"], 3);
        let issues = &report["check"]["issues"];
        assert_eq!(issues[0]["code"], "count");
        assert_eq!(issues[1]["strokes"], json!([2, 3]));
        assert_eq!(issues[2]["strokes"], json!([1, 2, 3]));
        assert_eq!(c.command_count(), 3);
        request.preview_only = true;
        let before = c.revision;
        assert_eq!(request.run(&mut c).unwrap()["check"], report["check"]);
        assert_eq!(c.revision, before);
        assert_eq!(c.command_count(), 3);
    }

    #[test]
    fn invalid_checks_do_not_change_history() {
        let mut c = Canvas::new(200, 100, 72, None).unwrap();
        let mut closed = args(
            json!([{"brush":"graphite","closed":true,"points":[[0.1,0.2],[42,40],[90,90]]}]),
            json!({"direction":"up"}),
        );
        closed.preview_only = false;
        assert!(closed.run(&mut c).is_err());
        assert_eq!(c.command_count(), 0);
        for (brush, check) in [
            ("graphite", json!({})),
            ("graphite", json!({"count":0})),
            ("ink", json!({"separate":true})),
        ] {
            let mut request = args(json!([{"brush":brush,"points":[[10,20],[12,50]]}]), check);
            request.preview_only = false;
            assert!(request.run(&mut c).is_err());
            assert_eq!(c.command_count(), 0);
        }
    }

    #[test]
    fn suggestions_replay_without_moving_the_root_or_changing_the_original() {
        for units in ["percent", "px"] {
            let mut c = Canvas::new(360, 180, 72, None).unwrap();
            let mut request = args(
                json!([
                    {"brush":"graphite","points":[[20,80],[30,60],[40,40]],"width":2},
                    {"brush":"graphite","points":[[20,80],[30,60],[40,40]],"width":2},
                    {"brush":"graphite","points":[[20,80],[45,55],[70,30]],"width":2}
                ]),
                json!({"separate":true,"direction":"up_right","shared_start":true,"suggest":true}),
            );
            if units == "px" {
                request.units = crate::freehand::Units::Px;
            }
            let original = request.strokes[0].points.clone();
            let report = request.run(&mut c).unwrap();
            assert_eq!(request.strokes[0].points, original);
            assert_eq!(report["check"]["ok"], false);
            let edits = report["check"]["suggestion"]["replace_points"]
                .as_array()
                .unwrap();
            assert_eq!(edits.len(), 1);
            for edit in edits {
                let index = edit["stroke"].as_u64().unwrap() as usize - 1;
                request.strokes[index].points =
                    serde_json::from_value(edit["points"].clone()).unwrap();
                assert_eq!(request.strokes[index].points[0], original[0]);
            }
            assert_eq!(request.run(&mut c).unwrap()["check"]["ok"], true);
            assert_eq!(c.command_count(), 0);
        }
    }

    #[test]
    fn wide_shared_fan_can_use_more_of_the_requested_quadrant() {
        let mut canvas = Canvas::new(640, 640, 72, None).unwrap();
        let mut request = args(
            Value::Array(
                (0..5)
                    .map(|i| {
                        json!({
                            "brush":"graphite","touch":"gesture","width":2,
                            "points":[[50,50],[56.+i as f32*0.1,33],[64,14-i]]
                        })
                    })
                    .collect(),
            ),
            json!({"shared_start":true,"direction":"up_right","separate":true,"suggest":true}),
        );
        let result = request.run(&mut canvas).unwrap();
        for edit in result["check"]["suggestion"]["replace_points"]
            .as_array()
            .unwrap()
        {
            let stroke = &mut request.strokes[edit["stroke"].as_u64().unwrap() as usize - 1];
            stroke.points = serde_json::from_value(edit["points"].clone()).unwrap();
            assert_eq!(stroke.width, Some(2.));
            assert_eq!(stroke.points[0], [50., 50.]);
        }
        assert_eq!(request.run(&mut canvas).unwrap()["check"]["ok"], true);
        assert_eq!(canvas.command_count(), 0);
    }

    #[test]
    fn impossible_separation_has_no_misleading_suggestion() {
        let mut c = Canvas::new(300, 300, 72, None).unwrap();
        let stroke = json!({"brush":"graphite","points":[[10,10],[11,11]],"width":5});
        let request = args(
            json!([stroke, stroke]),
            json!({"separate":true,"suggest":true}),
        );
        let report = request.run(&mut c).unwrap();
        assert_eq!(report["check"]["ok"], false);
        assert!(report["check"].get("suggestion").is_none());
    }

    #[test]
    fn pair_count_is_complete_but_the_list_is_bounded() {
        let mut c = Canvas::new(200, 100, 72, None).unwrap();
        let strokes = vec![json!({"brush":"graphite","points":[[20,15],[60,80]]}); 16];
        let request = args(json!(strokes), json!({"separate":true}));
        let result = request.run(&mut c).unwrap();
        let issue = &result["check"]["issues"][0];
        assert_eq!(issue["pair_count"], 120);
        assert_eq!(issue["pairs"].as_array().unwrap().len(), 12);
    }

    #[test]
    fn common_start_without_crowding() {
        let mut c = Canvas::new(300, 150, 72, None).unwrap();
        let request = args(
            json!([
                {"brush":"graphite","points":[[80,20],[75,80]],"width":1},
                {"brush":"graphite","points":[[80,20],[15,60]],"width":1}
            ]),
            json!({"shared_start":true,"direction":"down_left","separate":true}),
        );
        assert_eq!(request.run(&mut c).unwrap()["check"]["ok"], true);
    }
}
