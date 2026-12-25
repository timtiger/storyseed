use anyhow::{ensure, Result};
use storyseed_core::{
    review::{Correction, Measurement},
    Canvas,
};
use rmcp::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{json, Value};
#[cfg(test)]
mod tests;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReviewArgs {
    pub composition_id: String,
    /// One command number, counted from 1. Defaults to the latest stroke.
    stroke: Option<usize>,
    /// Inclusive [first,last] returned by draw_curves or draw_figure. Use instead of stroke.
    command_range: Option<[usize; 2]>,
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
        ensure!(
            self.command_range.is_none() || self.stroke.is_none(),
            "choose stroke or command_range"
        );
        let n = self.stroke.unwrap_or(c.command_count());
        let [first, last] = self.command_range.unwrap_or([n, n]);
        ensure!(
            first > 0 && first <= last && last <= c.command_count(),
            "use a command number from 1 to {} on a painted canvas",
            c.command_count()
        );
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
        let review = c.review_paint(first - 1..last, edit, self.apply)?;
        let applied = self.apply && review.after.is_some();
        let proposed = [review.range.start + 1, review.range.end];
        let mut report = json!({
            "composition_id":self.composition_id,"revision":c.revision,"applied":applied,
            "command_range":if applied{proposed}else{[first,last]},
            "units":"percent","before":describe(&review.before,size)
        });
        if let Some(after) = review.after {
            report["after"] = describe(&after, size);
            report["after_range"] = json!(proposed);
        }
        Ok(report)
    }
}
