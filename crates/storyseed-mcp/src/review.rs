use anyhow::{ensure, Result};
use rmcp::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{json, Value};
use storyseed_core::{
    review::{Correction, Measurement},
    Canvas,
};
#[cfg(test)]
mod tests;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Recolor {
    /// Exact base color from before.base_colors, e.g. #E45831.
    from: String,
    /// Replacement base color, e.g. #3865D2. Keeps gradient endpoints and opacity.
    to: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReviewArgs {
    pub composition_id: String,
    /// One command number, counted from 1. Defaults to the latest stroke.
    stroke: Option<usize>,
    /// Inclusive [first,last] returned by draw_curves or draw_figure. Use instead of stroke.
    command_range: Option<[usize; 2]>,
    /// Disjoint inclusive command ranges, e.g. [[45,45],[180,232]]. Supports center, target or recolor.
    command_ranges: Option<Vec<[usize; 2]>>,
    /// Select all draw_curves commands tagged with this object_id on this canvas.
    object_id: Option<String>,
    /// Replace one base color in the selection. Use separately from layout edits.
    recolor: Option<Recolor>,
    /// Move the selection center to [x,y] percent of the page.
    center: Option<[f32; 2]>,
    /// Fit and center in [left,top,right,bottom] percent. Use instead of center.
    target: Option<[f32; 4]>,
    /// Move in front of later strokes on this layer. Renumbers the affected commands.
    #[serde(default)]
    front: bool,
    /// Find the nearest unobstructed position without changing size or order.
    #[serde(default)]
    auto_place: bool,
    /// Default false. Inspect or preview without modifying the canvas.
    #[serde(default)]
    apply: bool,
    /// Optionally require this canvas revision to guard against intervening changes.
    revision: Option<u64>,
}

fn describe(m: &Measurement, size: [f32; 2]) -> Value {
    let mut report = json!(m);
    let mut findings = Vec::new();
    if let Some([l, t, r, b]) = m.bounds_px {
        let percent = |v: u32, i: usize| (v as f64 * 10000. / size[i] as f64).round() / 100.;
        report["bounds"] = json!([percent(l, 0), percent(t, 1), percent(r, 0), percent(b, 1)]);
        report["center"] = json!([percent(l + r, 0) / 2., percent(t + b, 1) / 2.]);
        report["aspect_ratio"] = json!(((r - l) as f64 * 1000. / (b - t) as f64).round() / 1000.);
        if m.visible_pixels == 0 {
            findings.push("hidden");
        } else if m.covered_percent >= 1. {
            findings.push("partly_covered");
        }
        if m.touches_edge {
            findings.push("touches_edge");
        }
    } else {
        findings.push("empty");
    }
    report["findings"] = json!(findings);
    report
}

impl ReviewArgs {
    pub fn run(&self, c: &mut Canvas) -> Result<Value> {
        ensure!(
            self.revision.is_none_or(|r| r == c.revision),
            "canvas revision changed, review the selection again"
        );
        let selectors = [
            self.stroke.is_some(),
            self.command_range.is_some(),
            self.command_ranges.is_some(),
            self.object_id.is_some(),
        ];
        ensure!(
            selectors.into_iter().filter(|v| *v).count() <= 1,
            "choose only one selection"
        );
        let mut ranges = if let Some(id) = &self.object_id {
            c.object_ranges(id)
        } else {
            let n = self.stroke.unwrap_or(c.command_count());
            let single = [self.command_range.unwrap_or([n, n])];
            let mut ranges = Vec::new();
            for &[first, last] in self.command_ranges.as_deref().unwrap_or(&single) {
                ensure!(
                    first > 0 && first <= last && last <= c.command_count(),
                    "use existing command numbers from 1 to {}",
                    c.command_count()
                );
                ranges.push(first - 1..last);
            }
            ranges.sort_by_key(|r| r.start);
            ranges
        };
        ensure!(!ranges.is_empty(), "empty selection or unknown object_id");
        ranges.dedup_by(|next, previous| {
            if previous.end == next.start {
                previous.end = next.end;
                true
            } else {
                false
            }
        });
        let encode = |rs: &[std::ops::Range<usize>]| {
            rs.iter().map(|r| [r.start + 1, r.end]).collect::<Vec<_>>()
        };
        let original = encode(&ranges);
        ensure!(
            self.center
                .iter()
                .flatten()
                .chain(self.target.iter().flatten())
                .all(|v| (0.0..=100.).contains(v)),
            "use page percentages in 0..100"
        );
        let size = [c.width as f32, c.height as f32];
        let edit = Correction {
            center: self
                .center
                .map(|v| std::array::from_fn(|i| v[i] * size[i] / 100.)),
            target: self
                .target
                .map(|v| std::array::from_fn(|i| v[i] * size[i % 2] / 100.)),
            front: self.front,
            auto_place: self.auto_place,
        };
        let (review, changed_commands) = if let Some(colors) = &self.recolor {
            ensure!(
                self.center.is_none() && self.target.is_none() && !self.front && !self.auto_place,
                "use recolor separately from layout edits"
            );
            let (report, count) = c.recolor_ranges(ranges, &colors.from, &colors.to, self.apply)?;
            (report, Some(count))
        } else {
            (c.review_ranges(ranges, edit, self.apply)?, None)
        };
        let applied = self.apply && review.after.is_some();
        let proposed = encode(&review.range);
        let current = if applied { &proposed } else { &original };
        let mut report = json!({
            "composition_id":self.composition_id,"revision":c.revision,"applied":applied,
            "command_ranges":current,
            "units":"percent","before":describe(&review.before,size)
        });
        if let Some(count) = changed_commands {
            report["changed_commands"] = json!(count);
        }
        if current.len() == 1 {
            report["command_range"] = json!(current[0]);
        }
        if let Some(id) = &self.object_id {
            report["object_id"] = json!(id);
        }
        if let Some(after) = review.after {
            report["after"] = describe(&after, size);
            if proposed.len() == 1 {
                report["after_range"] = json!(proposed[0]);
            }
            report["after_ranges"] = json!(proposed);
        }
        Ok(report)
    }
}
