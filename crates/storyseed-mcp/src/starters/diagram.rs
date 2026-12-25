//! Ordered flows use adjacent cells so each arrow fits entirely in one gutter.
use super::{known, layout, Labels, Overrides, Page, Slots, Step, Tool};
use anyhow::{ensure, Context, Result};
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Value};
use storyseed_core::Canvas;

#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(untagged, deny_unknown_fields)]
pub(super) enum Node {
    Label(String),
    Card {
        title: String,
        #[serde(default)]
        detail: String,
    },
}

impl Node {
    fn parts(&self) -> (&str, &str) {
        match self {
            Self::Label(title) => (title, ""),
            Self::Card { title, detail } => (title, detail),
        }
    }
}

pub(super) fn read_steps<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Vec<Node>>, D::Error> {
    Vec::deserialize(d).map(Some)
}

fn measure(s: &str, size: f32) -> f32 {
    Canvas::measure_text_width_str(s, size, true)
}

struct Text<'a> {
    lines: Vec<&'a str>,
    size: f32,
}

impl<'a> Text<'a> {
    fn fit(text: &'a str, width: f32, height: f32, max_size: f32) -> Self {
        let size_for = |s: &str| 100. * width / measure(s, 100.).max(1.);
        let size = size_for(text).min(height / 1.3).min(max_size);
        if size < max_size * 0.8 {
            if let Some((first, second)) =
                layout::split_balanced(text, width * 100. / 12., |s| measure(s, 100.))
            {
                let pair = size_for(first)
                    .min(size_for(second))
                    .min(height / 2.55)
                    .min(max_size);
                if pair > size {
                    return Self {
                        lines: vec![first, second],
                        size: pair,
                    };
                }
            }
        }
        Self {
            lines: vec![text],
            size,
        }
    }

    fn draw(&self, commands: &mut Vec<Value>, x: f32, cy: f32, scale: f32, color: &str) {
        for (i, line) in self.lines.iter().enumerate() {
            let offset = i as f32 - (self.lines.len() - 1) as f32 / 2.;
            commands.push(
                json!({"type":"text","text":line,"color":color,"align":"left",
                "x":x*scale,"y":(cy+(0.34+offset*1.2)*self.size)*scale,
                "font_size":self.size*scale,"font_weight":"bold"}),
            );
        }
    }
}

const MARGIN: f32 = 38.;

struct Grid<'a> {
    cols: usize,
    rows: usize,
    w: f32,
    h: f32,
    y: f32,
    gap: f32,
    inline: bool,
    labels: Vec<(Text<'a>, Option<Text<'a>>)>,
    score: f32,
}

impl<'a> Grid<'a> {
    fn candidate(
        nodes: &'a [Node],
        cols: usize,
        width: f32,
        height: f32,
        top: f32,
    ) -> Option<Self> {
        let rows = nodes.len().div_ceil(cols);

        let available = height - MARGIN - top;
        let gap = if available / (rows as f32) < 110. {
            22.
        } else {
            34.
        };
        let w = (width - 2. * MARGIN + gap) / cols as f32 - gap;
        let h = ((available + gap) / rows as f32 - gap).min(270.);
        if w < 124. || h < 54. {
            return None;
        }
        let inline = w > h * 2.25 || h < 86.;
        let text_width = w - if inline { 64. } else { 36. };
        let text_height = (h - if inline { 16. } else { 49. }).min(98.);
        let mut min_font = 32_f32;
        let mut labels = Vec::new();
        for node in nodes {
            let (title, detail) = node.parts();
            let detail = detail.trim();
            let title_area = if detail.is_empty() {
                text_height
            } else {
                text_height * 0.55
            };
            let title = Text::fit(title, text_width, title_area, 29.);
            min_font = min_font.min(title.size);
            let detail = (!detail.is_empty())
                .then(|| Text::fit(detail, text_width, text_height * 0.45, 17.));
            if let Some(line) = &detail {
                min_font = min_font.min(line.size * 1.25);
            }
            if min_font < 14. {
                return None;
            }
            labels.push((title, detail));
        }
        // Prefer readable text and full rows, with a single column on tall pages.
        let empty = rows * cols - nodes.len();
        let shape = (w / h / 1.65).ln().abs();
        let vertical = if width < height && cols == 1 { 6. } else { 0. };
        let score = min_font.min(22.) - 6. * empty as f32 - 5. * shape + vertical;
        let y = top + (available - (h + gap) * rows as f32 + gap) / 2.;
        Some(Self {
            cols,
            rows,
            w,
            h,
            y,
            gap,
            inline,
            labels,
            score,
        })
    }

    fn origin(&self, i: usize) -> (f32, f32) {
        let row = i / self.cols;
        let mut col = i % self.cols;
        if row % 2 == 1 {
            col = self.cols - 1 - col;
        }
        (
            MARGIN + col as f32 * (self.w + self.gap),
            self.y + row as f32 * (self.h + self.gap),
        )
    }

    fn draw(&self, out: &mut Vec<Value>, s: f32, palette: &Labels) {
        for (i, (title, detail)) in self.labels.iter().enumerate() {
            let (x, y) = self.origin(i);
            let (w, h) = (self.w, self.h);
            let last = i + 1 == self.labels.len();
            let fill = if i == 0 {
                "ink"
            } else if last {
                "highlight"
            } else {
                "accent"
            };
            out.push(
                json!({"type":"rect","x":x*s,"y":y*s,"width":w*s,"height":h*s,
                "radius":14.*s,"fill":palette[fill]}),
            );
            let mid = y + h / 2.;
            let number_y = if self.inline { mid } else { y + 25. };
            let number_size = if self.inline { 16. } else { 17. };
            Text {
                lines: vec![&format!("{:02}", i + 1)],
                size: number_size,
            }
            .draw(
                out,
                x + if self.inline { 13. } else { 18. },
                number_y,
                s,
                "#FFDE98",
            );
            let (tx, ty, area) = if self.inline {
                (x + 50., mid, h - 16.)
            } else {
                (x + 18., mid + 11., h - 49.)
            };
            if let Some(detail) = detail {
                let area = area.min(98.);
                title.draw(out, tx, ty - area * 0.225, s, "#FFFFFF");
                detail.draw(out, tx, ty + area * 0.275, s, "#F8F2DF");
            } else {
                title.draw(out, tx, ty, s, "#FFFFFF");
            }
            if !last {
                let (nx, ny) = self.origin(i + 1);
                let (x1, y1, x2, y2) = if ny > y {
                    (x + w / 2., y + h + 5., x + w / 2., ny - 5.)
                } else if nx > x {
                    (x + w + 5., mid, nx - 5., mid)
                } else {
                    (x - 5., mid, nx + w + 5., mid)
                };
                out.push(
                    json!({"type":"arrow","x1":x1*s,"y1":y1*s,"x2":x2*s,"y2":y2*s,
                    "width":3.*s,"head_size":(self.gap*0.3).min(10.)*s,"color":palette["ink"]}),
                );
            }
        }
    }
}

pub(super) fn recipe(page: &Page, id: &str, edits: &Overrides) -> Result<(Vec<Step>, Slots)> {
    let sample = edits.starter_steps.is_none();
    let nodes: Vec<Node> = match &edits.starter_steps {
        Some(items) => items.clone(),
        None => serde_json::from_str(page.source)?,
    };
    ensure!(
        (2..=10).contains(&nodes.len()),
        "starter_steps needs 2-10 ordered steps"
    );
    let valid = |s: &str| s.len() <= 512 && !s.chars().any(char::is_control);
    for (i, node) in nodes.iter().enumerate() {
        let (title, detail) = node.parts();
        ensure!(
            valid(title) && !title.trim().is_empty() && valid(detail),
            "step {} needs a non-empty title and single-line text up to 512 bytes",
            i + 1
        );
    }
    let (title, subtitle) = if sample {
        ("一张插画的诞生", "从想法到交付")
    } else {
        ("流程图", "")
    };
    let mut slots = Slots {
        starter_text: Labels::from([
            ("title".into(), title.into()),
            ("subtitle".into(), subtitle.into()),
        ]),
        starter_colors: Labels::from([
            ("ink".into(), "#122D39".into()),
            ("accent".into(), "#126E6A".into()),
            ("highlight".into(), "#A64328".into()),
        ]),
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
    for (key, value) in &mut palette {
        if let Some(color) = edits.color_override(key)? {
            *value = color.into();
        }
    }
    let word = |key: &str| {
        edits
            .starter_text
            .get(key)
            .unwrap_or(&slots.starter_text[key])
            .as_str()
    };
    let (title, subtitle) = (word("title"), word("subtitle"));
    ensure!(
        valid(title) && !title.trim().is_empty() && valid(subtitle),
        "diagram needs a title and single-line text"
    );
    let s = page.width.min(page.height) as f32 / 540.;
    let (w, h) = (page.width as f32 / s, page.height as f32 / s);
    let mut commands = Vec::new();
    let mut top = 26.;
    for (label, size, color) in [(title, 38., "ink"), (subtitle, 18., "accent")] {
        if label.trim().is_empty() {
            continue;
        }
        let text = Text::fit(label, w - 2. * MARGIN, size * 2.6, size);
        ensure!(text.size >= 14., "shorten diagram title or subtitle");
        let block = text.lines.len() as f32 * text.size * 1.3;
        text.draw(&mut commands, MARGIN, top + block / 2., s, &palette[color]);
        top += block + 10.;
    }
    let grid = (1..=nodes.len())
        .filter_map(|cols| Grid::candidate(&nodes, cols, w, h, top + 19.))
        .max_by(|a, b| a.score.total_cmp(&b.score))
        .context(
            "diagram text does not fit. Shorten labels, reduce steps or change aspect ratio",
        )?;
    grid.draw(&mut commands, s, &palette);
    slots.diagram = Some(json!({"sample":sample,"columns":grid.cols,"rows":grid.rows,
        "reading":if grid.cols==1 {"down"} else if grid.rows==1 {"right"} else {"alternating rows starting right"}}));
    slots.starter_steps = Some(nodes);
    Ok((
        vec![Step {
            tool: Tool::Draw,
            arguments: json!({"composition_id":id,"commands":commands}),
        }],
        slots,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::starters::{HelpArgs, Starter};

    #[test]
    fn only_omitted_steps_select_the_sample() -> Result<()> {
        let sample = Starter::Diagram
            .page()
            .instructions(true, &Overrides::default())?;
        assert_eq!(sample["diagram"]["sample"], true);
        for invalid in [
            json!(null),
            json!(["A", false]),
            json!(["A",{"detail":"D"}]),
            json!(["A",{"title":"B","next":1}]),
        ] {
            assert!(serde_json::from_value::<HelpArgs>(
                json!({"starter":"diagram","starter_steps":invalid})
            )
            .is_err());
        }
        Ok(())
    }

    #[test]
    fn mixed_steps_keep_order_and_dont_inherit_sample_titles() -> Result<()> {
        let nodes = json!(["Draft",{"title":"Review","detail":"Check labels"},"Export"]);
        let args: HelpArgs =
            serde_json::from_value(json!({"starter":"diagram","starter_steps":nodes,
            "starter_colors":{"highlight":"#AA3344"}}))?;
        let recipe = args.recipe(Starter::Diagram)?;
        assert_eq!(recipe["starter_steps"], nodes);
        assert_eq!(recipe["starter_text"]["subtitle"], "");
        let commands = recipe["steps"][0]["arguments"]["commands"]
            .as_array()
            .unwrap();
        assert_eq!(
            commands
                .iter()
                .filter(|c| c["type"] == "rect")
                .last()
                .unwrap()["fill"],
            "#AA3344"
        );
        assert_eq!(commands.iter().filter(|c| c["type"] == "arrow").count(), 2);
        Ok(())
    }

    #[test]
    fn wrapped_text_stays_inside_cards_at_all_densities() -> Result<()> {
        for (w, h) in [(320, 320), (1280, 720), (720, 1280), (800, 320), (320, 800)] {
            for count in 2..=10 {
                let nodes =
                    vec![json!({"title":"观察候鸟","detail":"记下日期和位置"}); count];
                let args: HelpArgs = serde_json::from_value(json!({"starter":"diagram",
                    "width":w,"height":h,"starter_steps":nodes,"starter_text":{"subtitle":"沿海观测"}}))?;
                let recipe = args.recipe(Starter::Diagram)?;
                let mut card = None;
                for c in recipe["steps"][0]["arguments"]["commands"]
                    .as_array()
                    .unwrap()
                {
                    let n = |k: &str| c[k].as_f64().unwrap() as f32;
                    if c["type"] == "rect" {
                        card = Some((n("x"), n("y"), n("width"), n("height")));
                    } else if c["type"] == "text" {
                        let (x, y, width, height) = card.unwrap_or((0., 0., w as f32, h as f32));
                        let size = n("font_size");
                        let length = measure(c["text"].as_str().unwrap(), size);
                        assert!(
                            n("x") >= x && n("x") + length <= x + width,
                            "{w}x{h} {count} {c}"
                        );
                        assert!(
                            n("y") - size >= y && n("y") + size * 0.25 <= y + height,
                            "{w}x{h} {count} {c}"
                        );
                    }
                }
            }
        }
        Ok(())
    }
}
