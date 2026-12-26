//! Arrange an ordered action sheet at one scale, with a common floor per row.
use super::{responsive::Placement, FigureArgs, Overrides, Page, Slots, Step, Tool};
use crate::freehand::figure::Expression;
use anyhow::{ensure, Context, Result};
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, Deserialize, Serialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(super) enum Pose {
    Stand,
    Wave,
    Stride,
    Jump,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(untagged, deny_unknown_fields)]
pub(super) enum Action {
    Name(Pose),
    Person {
        pose: Pose,
        #[serde(default)]
        expression: Expression,
        #[serde(default)]
        mirror: bool,
        /// Individual coat, overriding starter_colors.coat.
        #[serde(skip_serializing_if = "Option::is_none")]
        color: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        skin: Option<String>,
    },
}

pub(super) fn read_poses<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Vec<Action>>, D::Error> {
    Vec::deserialize(d).map(Some)
}

#[derive(Deserialize)]
struct Sheet {
    sample: Vec<Action>,
    backdrop: Vec<Value>,
}

struct Grid {
    columns: usize,
    rows: usize,
    side: f64,
    dx: f64,
    dy: f64,
}

impl Grid {
    fn fit(w: f64, h: f64, n: usize) -> Self {
        // The ink of each built-in pose fits within +/- 36% of frame center.
        // The outer frames must still be entirely on the canvas.
        let mut columns = 1;
        let mut side = 0.;
        for count in 1..=n {
            let width = 1.04 + 0.84 * (count - 1) as f64;
            let candidate = (w / width).min(h / (1.16 * n.div_ceil(count) as f64));
            if candidate > side {
                columns = count;
                side = candidate;
            }
        }
        let rows = n.div_ceil(columns);
        let dx = ((w - 1.04 * side) / columns.saturating_sub(1).max(1) as f64).min(1.15 * side);
        let dy = (h / rows as f64).min(1.36 * side);
        Self {
            columns,
            rows,
            side,
            dx,
            dy,
        }
    }

    fn ground(&self, w: f64, h: f64, n: usize, i: usize) -> [f64; 2] {
        let row = i / self.columns;
        let col = i % self.columns;
        let count = (n - row * self.columns).min(self.columns);
        let x = w / 2. + (col as f64 - (count - 1) as f64 / 2.) * self.dx;
        let y = h / 2. + (row as f64 - (self.rows - 1) as f64 / 2.) * self.dy + 0.43 * self.side;
        [x, y]
    }
}

pub(super) fn recipe(page: &Page, id: &str, edits: &Overrides) -> Result<(Vec<Step>, Slots)> {
    let sheet: Sheet = serde_json::from_str(page.source)?;
    let actions = edits.starter_poses.as_deref().unwrap_or(&sheet.sample);
    let n = actions.len();
    ensure!((1..=6).contains(&n), "starter_poses needs 1 to 6 actions");
    let (w, h) = (page.width as f64, page.height as f64);
    let grid = Grid::fit(w, h, n);
    let side = grid.side;
    let mut commands = Vec::new();
    let mut ground = Vec::new();
    let mut people = Vec::new();
    for (i, action) in actions.iter().enumerate() {
        let [x, y] = grid.ground(w, h, n, i);
        ground.push([x, y]);
        let frame = Placement::pin((50., 0.), (x, y), side / 100.);
        for mut cmd in sheet.backdrop.iter().cloned() {
            frame.apply(&mut cmd)?;
            commands.push(cmd);
        }
        let (pose, mut args) = match action {
            Action::Name(pose) => (*pose, json!({"pose":pose})),
            Action::Person { pose, .. } => (*pose, serde_json::to_value(action)?),
        };
        args["composition_id"] = json!(id);
        let figure: FigureArgs = serde_json::from_value(args.clone())?;
        let [_, hi] = figure
            .frame_extent()
            .with_context(|| format!("starter_poses[{i}]"))?;
        // Align the actual lower shoe, leaving a deliberate gap for jumps.
        let lift = if pose == Pose::Jump { 15. } else { 0. };
        let top = y - side * (f64::from(hi[1]) + lift) / 100.;
        args["bounds"] = json!([
            (x - side / 2.) * 100. / w,
            top * 100. / h,
            (x + side / 2.) * 100. / w,
            (top + side) * 100. / h
        ]);
        args["color"] = json!("#177975");
        args["color_slot"] = json!("coat");
        people.push(Step {
            tool: Tool::DrawFigure,
            arguments: args,
        });
    }
    let mut steps = vec![Step {
        tool: Tool::Draw,
        arguments: json!({"composition_id":id,"commands":commands}),
    }];
    steps.extend(people);
    let mut slots = edits.apply(&mut steps, page)?;
    // Keep the shared coat slot available even if everyone chose their own.
    for (action, step) in actions.iter().zip(&mut steps[1..]) {
        if let Action::Person {
            color: Some(color), ..
        } = action
        {
            step.arguments["color"] = json!(color);
        }
    }
    slots.figure_layout = Some(
        json!({"starter_poses":actions,"columns":grid.columns,"rows":grid.rows,
        "side":side,"ground":ground,"choices":["stand","wave","stride","jump"]}),
    );
    Ok((steps, slots))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::starters::Starter;

    #[test]
    fn only_supported_pose_fields_are_forwarded() -> Result<()> {
        for invalid in [
            json!(null),
            json!(["sit"]),
            json!([{"pose":"jump","preview_only":true}]),
            json!([{"pose":"wave","expression":"none"}]),
            json!([{"pose":"stand","bounds":[1,2,3,4]}]),
        ] {
            assert!(serde_json::from_value::<Overrides>(json!({"starter_poses":invalid})).is_err());
        }
        let edits: Overrides = serde_json::from_value(json!({"starter_colors":{"coat":"#624713"},
            "starter_poses":["stand",{"pose":"jump","color":"#BDBDBD","mirror":true,"expression":"closed"}]}))?;
        assert!(!edits.is_empty());
        assert!(Starter::Comic.page().steps("sheet", &edits).is_err());
        let (steps, _) = Starter::Figure.page().steps("sheet", &edits)?;
        assert_eq!(steps[1].arguments["color"], "#624713");
        assert_eq!(steps[2].arguments["color"], "#BDBDBD");
        assert_eq!(steps[2].arguments["mirror"], true);
        assert_eq!(steps[2].arguments["expression"], "closed");
        Ok(())
    }

    #[test]
    fn all_counts_keep_equal_scale_and_center_the_last_row() -> Result<()> {
        let mut page = Starter::Figure.page();
        for (w, h) in [
            (320, 800),
            (800, 320),
            (321, 321),
            (960, 540),
            (540, 960),
            (7680, 4320),
            (4320, 7680),
        ] {
            (page.width, page.height) = (w, h);
            for count in 1..=6 {
                let actions: Vec<_> = (0..count)
                    .map(
                        |i| json!({"pose":(["stand","wave","stride","jump"][i%4]),"mirror":i%2==1}),
                    )
                    .collect();
                let edits = serde_json::from_value(json!({"starter_poses":actions}))?;
                let (steps, slots) = page.steps("sheet", &edits)?;
                let layout = slots.figure_layout.unwrap();
                let side = layout["side"].as_f64().unwrap();
                let columns = layout["columns"].as_u64().unwrap() as usize;
                let centers: Vec<[f64; 2]> = serde_json::from_value(layout["ground"].clone())?;
                assert_eq!(centers.len(), count);
                assert_eq!(steps.len(), count + 1);
                for row in centers.chunks(columns) {
                    assert!((row[0][0] + row.last().unwrap()[0] - w as f64).abs() < 1e-6);
                    for pair in row.windows(2) {
                        assert_eq!(pair[0][1], pair[1][1]);
                        assert!(pair[1][0] - pair[0][0] > 0.83 * side);
                    }
                }
                for step in &steps[1..] {
                    let [l, t, r, b]: [f64; 4] =
                        serde_json::from_value(step.arguments["bounds"].clone())?;
                    assert!(l >= 0. && t >= 0. && r <= 100. && b <= 100. && side >= 32.);
                    assert!(((r - l) * w as f64 / 100. - side).abs() < 1e-6);
                    assert!(((b - t) * h as f64 / 100. - side).abs() < 1e-6);
                }
            }
        }
        Ok(())
    }
}
