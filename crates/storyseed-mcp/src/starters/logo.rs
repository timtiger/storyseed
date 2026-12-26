//! Fit the two text fields before centering the mark and its visible lettering.
use super::{responsive::Placement, Canvas, Overrides, Page, Slots, Step};
use anyhow::{Context, Result};
use serde_json::{json, Value};

#[derive(Default)]
struct Lettering {
    lines: Vec<Value>,
    width: f64,
    height: f64,
}

impl Lettering {
    fn add(&mut self, mut line: Value, first_in_field: bool) -> Result<()> {
        let text = line["text"].as_str().context("logo text")?;
        if text.trim().is_empty() {
            return Ok(());
        }
        let size = line["font_size"].as_f64().context("logo font size")?;
        let advance = Canvas::measure_text_width_str(text, size as f32, true);
        self.width = self.width.max(advance as f64);
        if !self.lines.is_empty() {
            self.height += if first_in_field { 22. } else { size * 0.24 };
        }
        line["y"] = json!(self.height + size * 0.84);
        self.height += size;
        self.lines.push(line);
        Ok(())
    }
}

pub(super) fn recipe(page: &Page, id: &str, edits: &Overrides) -> Result<(Vec<Step>, Slots)> {
    let scale = page.width.min(page.height) as f64 / 640.;
    let (w, h) = (page.width as f64 / scale, page.height as f64 / scale);
    let wide = page.width * 5 >= page.height * 7;
    let text_width = if wide { w * 0.49 } else { w * 0.84 };
    let mut steps: Vec<Step> = serde_json::from_str(page.source)?;
    let args = &mut steps.first_mut().context("logo step")?.arguments;
    args["composition_id"] = json!(id);
    for cmd in args["commands"].as_array_mut().context("logo commands")? {
        if cmd["type"] == "text" {
            cmd["slot_width"] = json!(text_width);
            cmd["block"] = cmd["slot"].clone();
        }
    }
    let mut slots = edits.apply(&mut steps, page)?;
    let commands = steps[0].arguments["commands"]
        .as_array_mut()
        .context("logo commands")?;
    let mut lettering = Lettering::default();
    let first_label = commands
        .iter()
        .position(|c| c["type"] == "text")
        .context("missing logo labels")?;
    let mut previous = None;
    for mut cmd in commands.drain(first_label..) {
        let block = cmd.as_object_mut().context("logo command")?.remove("block");
        lettering.add(cmd, previous != block)?;
        previous = block;
    }

    // The native bird spans [90,103]..[550,396]. Keep a single scale for both axes.
    let aspect = 460. / 293.;
    let (layout, span, mx, my, tx, ty) = if lettering.lines.is_empty() {
        ("icon", (w.min(h * aspect)) * 0.84, w / 2., h / 2., 0., 0.)
    } else if wide {
        let span = w * 0.35;
        let gap = w * 0.05;
        let left = (w - span - gap - lettering.width) / 2.;
        (
            "horizontal",
            span,
            left + span / 2.,
            h / 2.,
            left + span + gap,
            (h - lettering.height) / 2.,
        )
    } else {
        let gap = (h * 0.065).min(76.);
        let span = (w * 0.76).min((h * 0.86 - gap - lettering.height) * aspect);
        let top = (h - span / aspect - gap - lettering.height) / 2.;
        (
            "stacked",
            span,
            w / 2.,
            top + span / aspect / 2.,
            w / 2.,
            top + span / aspect + gap,
        )
    };
    let icon = Placement::pin((320., 249.5), (mx * scale, my * scale), span * scale / 460.);
    for cmd in commands.iter_mut() {
        icon.apply(cmd)?;
    }
    let copy = Placement::pin((0., 0.), (tx * scale, ty * scale), scale);
    for mut line in lettering.lines {
        line["x"] = json!(0);
        line["align"] = json!(if wide { "left" } else { "center" });
        copy.apply(&mut line)?;
        commands.push(line);
    }
    slots.logo = Some(json!({"layout":layout,"icon":[(mx-span/2.)*scale,
        (my-span/aspect/2.)*scale,span*scale,span/aspect*scale]}));
    Ok((steps, slots))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::starters::Starter;

    fn render(w: u32, h: u32, name: &str, tagline: &str) -> Result<Value> {
        let mut page = Starter::Logo.page();
        (page.width, page.height) = (w, h);
        let edits =
            serde_json::from_value(json!({"starter_text":{"name":name,"tagline":tagline}}))?;
        page.instructions(false, &edits)
    }

    #[test]
    fn optional_lines_recenter_the_remaining_content() {
        for (w, h) in [(800, 320), (320, 320), (320, 800)] {
            let icon = render(w, h, "", "  ").unwrap();
            assert_eq!(icon["logo"]["layout"], "icon");
            let rect = icon["logo"]["icon"].as_array().unwrap();
            for (i, extent) in [w, h].into_iter().enumerate() {
                let center = rect[i].as_f64().unwrap() + rect[i + 2].as_f64().unwrap() / 2.;
                assert!((center - extent as f64 / 2.).abs() < 0.01);
            }
            for (name, tagline, count) in [
                ("", "", 0),
                ("风", "", 1),
                ("", "FLY", 1),
                ("海岸\n自然学校", "Coast\nSchool", 4),
            ] {
                let result = render(w, h, name, tagline).unwrap();
                let commands = result["steps"][0]["arguments"]["commands"]
                    .as_array()
                    .unwrap();
                assert_eq!(
                    commands.iter().filter(|c| c["type"] == "text").count(),
                    count
                );
            }
        }
    }

    #[test]
    fn wrap_words_without_truncating_or_splitting_them() {
        let name = "Coastal Migratory Bird Observatory";
        let result = render(960, 540, name, "").unwrap();
        let lines: Vec<_> = result["steps"][0]["arguments"]["commands"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|c| c["text"].as_str())
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines.join(" "), name);
        for invalid in ["a\nb\nc", "\nname", &"X".repeat(160)] {
            assert!(render(640, 640, invalid, "").is_err());
            assert!(render(640, 640, "brand", invalid).is_err());
        }
    }
}
