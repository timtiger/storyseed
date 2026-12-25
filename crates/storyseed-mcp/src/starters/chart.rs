//! A single numeric series compiled to editable native draw commands.
use super::{known, Labels, Overrides, Page, Slots, Step, Tool};
use anyhow::{ensure, Result};
use serde::{Deserialize, Deserializer};
use serde_json::{json, Value};
use storyseed_core::Canvas;

pub(super) type Series = Vec<(String, f64)>;

// Only omission selects the example. Explicit null should not invent data.
pub(super) fn read_data<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Series>, D::Error> {
    Series::deserialize(d).map(Some)
}

struct Axis {
    low: i32,
    high: i32,
    step: f64,
}

impl Axis {
    fn new(data: &Series) -> Self {
        let min = data.iter().map(|p| p.1).fold(0., f64::min);
        let max = data.iter().map(|p| p.1).fold(0., f64::max);
        let mut target = (max - min) / 5.;
        if data.iter().all(|(_, n)| n.fract() == 0.) {
            target = target.max(1.);
        }
        // Use integer tick indices instead of repeatedly adding a decimal.
        let decade = 10_f64.powi(target.log10().floor() as i32);
        let step = [1., 2., 5., 10.]
            .into_iter()
            .map(|n| n * decade)
            .find(|n| *n >= target * (1. - 1e-12))
            .unwrap();
        let ticks = |v: f64| {
            if v == 0. {
                0
            } else {
                ((v / step - 1e-12).ceil() as i32).max(1)
            }
        };
        Self {
            low: -ticks(-min),
            high: if min == max { 1 } else { ticks(max) },
            step,
        }
    }

    fn fraction(&self, value: f64) -> f64 {
        ((value / self.step - self.low as f64) / (self.high - self.low) as f64).clamp(0., 1.)
    }

    // Subtracting two nearly equal screen coordinates can erase tiny values.
    fn length(&self, value: f64, span: f64) -> f64 {
        span * (value.abs() / self.step) / (self.high - self.low) as f64
    }

    fn ticks(&self) -> impl Iterator<Item = (f64, String)> + '_ {
        (self.low..=self.high).map(|i| {
            let n = i as f64 * self.step;
            let text = if i == 0 {
                "0".to_owned()
            } else if !(0.001..1e6).contains(&n.abs()) {
                format!("{n:.1e}").replace(".0e", "e")
            } else {
                format!("{n:.10}")
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .to_owned()
            };
            (n, text)
        })
    }
}

fn measure(text: &str, size: f64) -> f64 {
    Canvas::measure_text_width_str(text, size as f32, true) as f64
}

fn fit(text: &str, size: f64, width: f64) -> Result<f64> {
    let px = size * (width / measure(text, size).max(1.)).min(1.);
    ensure!(
        px >= 11.,
        "chart text too wide. Shorten labels or use a wider canvas"
    );
    Ok(px)
}

fn number(value: f64) -> String {
    if value == 0. {
        "0".into()
    } else {
        value.to_string()
    }
}

struct Plot {
    scale: f64,
    palette: Labels,
    commands: Vec<Value>,
    peak: Option<f64>,
    subpixel: Vec<usize>,
}

impl Plot {
    fn text(&mut self, text: &str, x: f64, y: f64, size: f64, align: &str, color: &str) {
        let s = self.scale;
        self.commands
            .push(json!({"type":"text","text":text,"x":x*s,"y":y*s,
            "font_size":size*s,"font_weight":"bold","align":align,"color":self.palette[color]}));
    }

    fn guide(&mut self, a: [f64; 2], b: [f64; 2], zero: bool) {
        let s = self.scale;
        let color = if zero { "labels" } else { "grid" };
        self.commands.push(
            json!({"type":"line","x1":a[0]*s,"y1":a[1]*s,"x2":b[0]*s,"y2":b[1]*s,
            "color":self.palette[color],"width":(if zero {1.8*s} else {s}).max(1.)}),
        );
    }

    fn bar(&mut self, index: usize, n: f64, rect: [f64; 4]) {
        if n == 0. {
            return;
        }
        let [x, y, w, h] = rect.map(|v| v * self.scale);
        if w.min(h) < 1. {
            self.subpixel.push(index + 1);
        }
        let color = if n < 0. {
            "negative"
        } else if Some(n) == self.peak {
            "highlight"
        } else {
            "bars"
        };
        self.commands
            .push(json!({"type":"rect","x":x,"y":y,"width":w,"height":h,
            "radius":0,"fill":self.palette[color]}));
    }

    fn columns(&mut self, axis: &Axis, data: &Series, area: [f64; 4]) {
        let [left, top, right, bottom] = area;
        let pitch = (right - left) / data.len() as f64;
        let width = (pitch * 0.56).min(115.);
        let y = |n| bottom - (bottom - top) * axis.fraction(n);
        let base = y(0.);
        for (tick, text) in axis.ticks() {
            let level = y(tick);
            self.text(&text, left - 15., level + 5., 15., "right", "labels");
            // Leave a break in the grid behind each value label.
            let mut start = left;
            for (i, (_, n)) in data.iter().enumerate() {
                let label = y(*n) + if *n < 0. { 20. } else { -20. };
                if (label - level).abs() < 14. {
                    let center = left + (i as f64 + 0.5) * pitch;
                    let half = measure(&number(*n), 20.) / 2. + 5.;
                    self.guide([start, level], [center - half, level], tick == 0.);
                    start = center + half;
                }
            }
            self.guide([start, level], [right, level], tick == 0.);
        }
        for (i, (label, n)) in data.iter().enumerate() {
            let x = left + (i as f64 + 0.5) * pitch;
            let end = y(*n);
            self.bar(
                i,
                *n,
                [
                    x - width / 2.,
                    base.min(end),
                    width,
                    axis.length(*n, bottom - top),
                ],
            );
            self.text(
                &number(*n),
                x,
                end + if *n < 0. { 27. } else { -13. },
                20.,
                "center",
                "ink",
            );
            self.text(
                label,
                x,
                bottom + if axis.low < 0 { 64. } else { 38. },
                17.,
                "center",
                "labels",
            );
        }
    }

    fn rows(&mut self, axis: &Axis, data: &Series, area: [f64; 4]) -> Result<()> {
        let [left, top, right, bottom] = area;
        let pitch = (bottom - top) / data.len() as f64;
        let thick = (pitch * 0.31).min(52.);
        let size = (pitch * 0.38).clamp(11., 23.);
        let x = |n| left + (right - left) * axis.fraction(n);
        let base = x(0.);
        let tick_width = (right - left) / (axis.high - axis.low) as f64;
        let ticks = axis.ticks().collect::<Vec<_>>();
        for (tick, text) in &ticks {
            self.text(
                text,
                x(*tick),
                bottom + 25.,
                fit(text, 15., tick_width - 8.)?,
                "center",
                "labels",
            );
        }
        for (i, (label, n)) in data.iter().enumerate() {
            let value = number(*n);
            let y = top + pitch * (i as f64 + 0.5);
            let bar_y = y + size * 0.60 - thick / 2.;
            let baseline = bar_y - size * 0.43;
            let font = fit(label, size, right - left - measure(&value, size) - 22.)?;
            self.text(label, left, baseline, font, "left", "ink");
            self.text(&value, right, baseline, size, "right", "ink");
            for (tick, _) in &ticks {
                self.guide([x(*tick), bar_y], [x(*tick), bar_y + thick], *tick == 0.);
            }
            self.bar(
                i,
                *n,
                [base.min(x(*n)), bar_y, axis.length(*n, right - left), thick],
            );
        }
        Ok(())
    }
}

pub(super) fn recipe(page: &Page, id: &str, edits: &Overrides) -> Result<(Vec<Step>, Slots)> {
    let sample = edits.starter_data.is_none();
    let data: Series = match &edits.starter_data {
        Some(values) => values.clone(),
        None => serde_json::from_str(page.source)?,
    };
    ensure!(
        (1..=12).contains(&data.len()),
        "starter_data needs 1-12 [label, number] pairs"
    );
    let valid = |s: &str| s.len() <= 512 && !s.chars().any(char::is_control);
    for (i, (label, n)) in data.iter().enumerate() {
        ensure!(
            valid(label) && !label.trim().is_empty(),
            "invalid chart label at row {}",
            i + 1
        );
        ensure!(
            *n == 0. || (1e-9..=1e12).contains(&n.abs()),
            "chart row {} requires zero or magnitude 1e-9 to 1e12",
            i + 1
        );
    }
    let defaults = if sample {
        ["每月完成插画", "上半年  /  单位：张  /  示例数据"]
    } else {
        ["数据对比", ""]
    };
    let mut slots = Slots {
        starter_text: Labels::from([
            ("title".into(), defaults[0].into()),
            ("subtitle".into(), defaults[1].into()),
        ]),
        starter_colors: [
            ("ink", "#FFF4D9"),
            ("labels", "#98D8BE"),
            ("grid", "#36505C"),
            ("bars", "#65C4B3"),
            ("highlight", "#FBB955"),
            ("negative", "#FF896D"),
        ]
        .into_iter()
        .map(|(k, v)| (k.into(), v.into()))
        .collect(),
        ..Default::default()
    };
    known("starter_text", &edits.starter_text, &slots.starter_text)?;
    known(
        "starter_colors",
        &edits.starter_colors,
        &slots.starter_colors,
    )?;
    known(
        "starter_figures",
        &edits.starter_figures,
        &slots.starter_figures,
    )?;
    let mut palette = slots.starter_colors.clone();
    for (key, color) in &mut palette {
        if let Some(value) = edits.color_override(key)? {
            *color = value.into();
        }
    }
    let label = |key: &str| {
        edits
            .starter_text
            .get(key)
            .unwrap_or(&slots.starter_text[key])
    };
    let (title, subtitle) = (label("title"), label("subtitle"));
    ensure!(
        valid(title) && !title.trim().is_empty() && valid(subtitle),
        "chart needs a title and single-line text"
    );
    let scale = page.width.min(page.height) as f64 / 540.;
    let (w, h) = (page.width as f64 / scale, page.height as f64 / scale);
    let axis = Axis::new(&data);
    let peak = data.iter().map(|p| p.1).fold(0., f64::max);
    let mut plot = Plot {
        scale,
        palette,
        commands: vec![],
        subpixel: vec![],
        peak: (peak > 0. && data.iter().filter(|p| p.1 == peak).count() == 1).then_some(peak),
    };
    let margin = (w * 0.06).clamp(38., 65.);
    plot.text(
        title,
        margin,
        68.,
        fit(title, 36., w - 2. * margin)?,
        "left",
        "ink",
    );
    let header = if subtitle.trim().is_empty() {
        82.
    } else {
        plot.text(
            subtitle,
            margin,
            106.,
            fit(subtitle, 17., w - 2. * margin)?,
            "left",
            "labels",
        );
        118.
    };
    let left = margin
        + 15.
        + axis
            .ticks()
            .map(|(_, t)| measure(&t, 15.))
            .fold(0., f64::max);
    let pitch = (w - margin - left) / data.len() as f64;
    let columns = w >= h
        && data
            .iter()
            .all(|(label, n)| measure(label, 17.).max(measure(&number(*n), 20.)) + 16. <= pitch);
    if columns {
        plot.columns(
            &axis,
            &data,
            [
                left,
                header + 55.,
                w - margin,
                h - if axis.low < 0 { 102. } else { 76. },
            ],
        );
    } else {
        let edge = axis
            .ticks()
            .map(|(_, t)| measure(&t, 15.) / 2. + 5.)
            .fold(margin, f64::max);
        plot.rows(&axis, &data, [edge, header + 13., w - edge, h - 62.])?;
    }
    slots.chart = Some(json!({"layout":if columns {"columns"} else {"rows"},
        "ticks":axis.ticks().map(|(_,t)|t).collect::<Vec<_>>(),
        "subpixel_rows_1based":plot.subpixel,"sample":sample}));
    slots.starter_data = Some(data);
    Ok((
        vec![Step {
            tool: Tool::Draw,
            arguments: json!({"composition_id":id,"commands":plot.commands}),
        }],
        slots,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::starters::{HelpArgs, Starter};

    #[test]
    fn axis_ticks_round_trip_and_cover_the_data() {
        for (a, b) in [
            (0., 0.),
            (-3., -1.),
            (0.001, 0.0011),
            (-1e-9, 1e-9),
            (-1e12, 1e-9),
            (-0.3, 0.7),
            (0., 1e12),
        ] {
            let axis = Axis::new(&vec![("A".into(), a), ("B".into(), b)]);
            let ticks: Vec<_> = axis
                .ticks()
                .map(|(n, label)| {
                    let parsed = label.parse::<f64>().unwrap();
                    assert!((parsed - n).abs() <= axis.step * 1e-10);
                    parsed
                })
                .collect();
            assert!((2..=7).contains(&ticks.len()));
            assert!(ticks.contains(&0.) && ticks.windows(2).all(|pair| pair[0] < pair[1]));
            assert!(ticks[0] <= a && *ticks.last().unwrap() >= b);
        }
    }

    #[test]
    fn malformed_data_never_uses_sample_values() {
        for data in [
            json!(null),
            json!([["A"]]),
            json!([["B", "4"]]),
            json!([["C", 1, 2]]),
        ] {
            assert!(serde_json::from_value::<HelpArgs>(
                json!({"starter":"chart","starter_data":data})
            )
            .is_err());
        }
    }

    #[test]
    fn tiny_bar_is_flagged_without_exaggerating_its_length() -> Result<()> {
        let args: HelpArgs = serde_json::from_value(json!({"starter":"chart",
            "starter_data":[["A",-1e12],["B",1e-9],["C",0]]}))?;
        let page = args.recipe(Starter::Chart)?;
        assert_eq!(page["chart"]["subpixel_rows_1based"], json!([2]));
        let heights: Vec<_> = page["steps"][0]["arguments"]["commands"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["type"] == "rect")
            .map(|c| c["height"].as_f64().unwrap())
            .collect();
        assert_eq!(heights.len(), 2);
        assert!((heights[1] / heights[0] - 1e-21).abs() < 1e-30);
        Ok(())
    }
}
