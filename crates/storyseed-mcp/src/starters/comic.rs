//! Reflow the 960x540 two-panel design. Only the returned draw_figure steps
//! use destination page percentages, so callers can reuse the same edits.
use super::{responsive::Placement, FigureArgs, Page, Step, Tool};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};

pub(super) struct Panel {
    x: f64,
    y: f64,
    source_x: f64,
    sx: f64,
    sy: f64,
}

impl Panel {
    pub(super) fn new(page: &Page, second: bool) -> Self {
        let (w, h) = (page.width as f64, page.height as f64);
        let gap = w.min(h) * 24. / 540.;
        let stacked = w <= h;
        let width = if stacked {
            w - 2. * gap
        } else {
            (w - 3. * gap) / 2.
        };
        let height = if stacked {
            (h - 3. * gap) / 2.
        } else {
            // On nearly square landscape pages the two narrow panels would
            // otherwise leave a large empty band between dialogue and cast.
            (h - 2. * gap).min(width * 1.48)
        };
        Self {
            x: gap + if second && !stacked { width + gap } else { 0. },
            y: if stacked {
                gap + if second { height + gap } else { 0. }
            } else {
                (h - height) / 2.
            },
            source_x: if second { 492. } else { 24. },
            sx: width / 444.,
            sy: height / 492.,
        }
    }

    fn map(&self, x: f64, y: f64) -> (f64, f64) {
        (
            self.x + (x - self.source_x) * self.sx,
            self.y + (y - 24.) * self.sy,
        )
    }

    fn scale(&self) -> f64 {
        self.sx.min(self.sy)
    }

    fn dialogue(&self, x: f64, y: f64) -> (f64, f64) {
        let (x, y) = self.map(x, y);
        (x, y + 112. * (self.sy - self.scale()))
    }

    pub(super) fn text_width_factor(&self) -> f32 {
        (self.sx / self.scale()) as f32
    }

    fn draw(&self, block: &str, cmd: &mut Value) -> Result<()> {
        let s = self.scale();
        let origin = self.source_x;
        let center = origin + 222.;
        let anchor = match block {
            "frame" | "sky" | "floor" => {
                let inset = if block == "frame" { 0. } else { 5. };
                let floor = block == "floor";
                cmd["width"] = json!(444. * self.sx / s - 2. * inset);
                cmd["height"] = json!(if floor {
                    97. * self.sy / s - inset
                } else {
                    492. * self.sy / s - 2. * inset
                });
                (origin, if floor { 419. } else { 24. })
            }
            "bubble" => {
                cmd["width"] = json!(358. * self.sx / s);
                (origin + 42., 102.)
            }
            "words" => (center, 102.),
            "tail" => (if origin == 24. { 142. } else { 794. }, 102.),
            "heart" => (830., 196.),
            _ => anyhow::bail!("unknown comic block {block}"),
        };
        let target = match block {
            "frame" | "sky" | "floor" => self.map(anchor.0, anchor.1),
            _ => self.dialogue(anchor.0, anchor.1),
        };
        Placement::pin(anchor, target, s).apply(cmd)
    }
}

// A figure fills a square centered in its frame. The painted extent depends
// on pose, subject and mirroring. Empty corners can overlap harmlessly.
struct Actor {
    index: usize,
    slot: String,
    frame: [f64; 4],
    ink: [f64; 4],
    shifted: bool,
}

impl Actor {
    fn new(index: usize, slot: String, args: &Value, panel: &Panel) -> Result<Self> {
        let figure: FigureArgs = serde_json::from_value(args.clone())
            .with_context(|| format!("invalid starter_figures.{slot}"))?;
        let [l, t, r, b]: [f64; 4] = serde_json::from_value(args["bounds"].clone())?;
        let (x, bottom) = panel.map(l * 9.6, b * 5.4);
        let w = (r - l) * 9.6 * panel.sx;
        let h = (b - t) * 5.4 * panel.scale();
        let side = w.min(h);
        ensure!(
            side >= 32.,
            "starter_figures.{slot}.bounds needs at least 32px per side after layout"
        );
        let [lo, hi] = figure.comic_extent()?;
        let px = |u: f32| x + w / 2. + (u as f64 - 50.) * side / 100.;
        let py = |v: f32| bottom - h / 2. + (v as f64 - 50.) * side / 100.;
        Ok(Self {
            index,
            slot,
            frame: [x, bottom - h, x + w, bottom],
            ink: [px(lo[0]), py(lo[1]), px(hi[0]), py(hi[1])],
            shifted: false,
        })
    }

    fn shift(&mut self, axis: usize, delta: f64) {
        if delta == 0. {
            return;
        }
        for rect in [&mut self.ink, &mut self.frame] {
            rect[axis] += delta;
            rect[axis + 2] += delta;
        }
        self.shifted = true;
    }

    fn keep_inside(&mut self, panel: &Panel) -> Result<()> {
        let inset = 7. * panel.scale();
        let min = panel.x + inset - self.ink[0];
        let max = panel.x + 444. * panel.sx - inset - self.ink[2];
        ensure!(
            min <= max,
            "{} does not fit the panel. Reduce its bounds",
            self.slot
        );
        self.shift(0, 0_f64.clamp(min, max));
        Ok(())
    }

    fn reserve_top(&mut self, panel: &Panel) -> Result<()> {
        let pad = 4. * panel.scale();
        let (hx, hy) = panel.dialogue(830., 196.);
        let heart = panel.source_x == 492.
            && self.ink[0] < hx + 24. * panel.scale()
            && self.ink[2] > hx - 24. * panel.scale();
        let limit = if heart {
            hy + 19. * panel.scale()
        } else {
            panel.dialogue(0., 102.).1 + 73. * panel.scale()
        };
        self.shift(1, (limit + pad - self.ink[1]).max(0.));
        ensure!(
            self.frame[3] <= panel.y + 492. * panel.sy - 5. * panel.scale(),
            "{} overlaps the speech bubble or heart. Reduce its height or move it sideways",
            self.slot
        );
        Ok(())
    }
}

fn separate(panel: &Panel, a: &mut Actor, b: &mut Actor) -> Result<()> {
    a.keep_inside(panel)?;
    b.keep_inside(panel)?;
    let (left, right) = if a.frame[0] + a.frame[2] <= b.frame[0] + b.frame[2] {
        (a, b)
    } else {
        (b, a)
    };
    let gap = 4. * panel.scale();
    if left.ink[3] + gap > right.ink[1] && right.ink[3] + gap > left.ink[1] {
        let overlap = (left.ink[2] + gap - right.ink[0]).max(0.);
        let room_left = (left.ink[0] - panel.x - 7. * panel.scale())
            .min(left.frame[0] - panel.x)
            .max(0.);
        let room_right = (panel.x + 444. * panel.sx - 7. * panel.scale() - right.ink[2])
            .min(panel.x + 444. * panel.sx - right.frame[2])
            .max(0.);
        ensure!(
            overlap <= room_left + room_right,
            "{} and {} overlap. Move them apart or reduce their bounds",
            left.slot,
            right.slot
        );
        let shift = (overlap / 2.).min(room_left).max(overlap - room_right);
        left.shift(0, -shift);
        right.shift(0, overlap - shift);
    }
    left.reserve_top(panel)?;
    right.reserve_top(panel)?;
    ensure!(
        left.ink[2] + gap <= right.ink[0] + 1e-6
            || left.ink[3] + gap <= right.ink[1]
            || right.ink[3] + gap <= left.ink[1],
        "moving actors clear of the bubble caused overlap. Reduce their bounds"
    );
    Ok(())
}

pub(super) fn arrange(page: &Page, steps: &mut [Step]) -> Result<Vec<String>> {
    let panels = [Panel::new(page, false), Panel::new(page, true)];
    let mut pairs = [Vec::new(), Vec::new()];
    let mut adjusted = Vec::new();
    let original = (page.width, page.height) == (960, 540);
    for (index, step) in steps.iter_mut().enumerate() {
        let args = &mut step.arguments;
        match step.tool {
            Tool::Draw => {
                for cmd in args["commands"].as_array_mut().context("comic commands")? {
                    let tag = cmd
                        .as_object_mut()
                        .context("comic command")?
                        .remove("block")
                        .context("missing comic block")?;
                    let (side, block) = tag
                        .as_str()
                        .and_then(|v| v.split_once('_'))
                        .context("comic block")?;
                    if !original {
                        panels[usize::from(side == "right")].draw(block, cmd)?;
                    }
                }
            }
            Tool::DrawFigure => {
                let slot = args
                    .as_object_mut()
                    .context("comic figure")?
                    .remove("figure_slot")
                    .context("figure slot")?;
                let name = slot.as_str().context("figure name")?;
                let side = usize::from(name.starts_with("right_"));
                pairs[side].push(Actor::new(index, name.to_owned(), args, &panels[side])?);
            }
            _ => anyhow::bail!("unsupported comic step"),
        }
    }
    for (panel, mut actors) in panels.iter().zip(pairs) {
        let [person, pet] = actors.as_mut_slice() else {
            anyhow::bail!("expected two actors")
        };
        separate(panel, person, pet)?;
        for actor in actors {
            if actor.shifted {
                adjusted.push(actor.slot);
            }
            if !original || actor.shifted {
                let percent = [page.width, page.height].map(|n| n as f64 / 100.);
                let bounds: [f32; 4] =
                    std::array::from_fn(|i| (actor.frame[i] / percent[i % 2]) as f32);
                // Use the same f32 arithmetic as draw_figure at the 32px limit.
                ensure!(
                    (bounds[2] - bounds[0]) * (page.width as f32 / 100.) >= 32.
                        && (bounds[3] - bounds[1]) * (page.height as f32 / 100.) >= 32.,
                    "increase the comic actor bounds to at least 32px per side"
                );
                steps[actor.index].arguments["bounds"] = json!(bounds);
            }
        }
    }
    Ok(adjusted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::starters::{HelpArgs, Starter};

    fn recipe(w: u32, h: u32, edits: Value) -> Result<Value> {
        let args: HelpArgs = serde_json::from_value(json!({
            "starter":"comic", "width":w, "height":h, "starter_figures":edits
        }))?;
        args.recipe(Starter::Comic)
    }

    #[test]
    fn default_actors_clear_the_bubbles_and_heart_at_each_orientation() {
        for (w, h) in [
            (960, 540),
            (540, 960),
            (720, 720),
            (401, 400),
            (800, 320),
            (320, 800),
        ] {
            for side in ["left", "right"] {
                for pose in ["wave", "stand", "jump", "stride"] {
                    for mirror in [false, true] {
                        for subject in ["cat", "fox"] {
                            for reflect in [false, true] {
                                let result = recipe(
                                    w,
                                    h,
                                    json!({
                                        (format!("{side}_person")):{"pose":pose,"mirror":mirror},
                                        (format!("{side}_pet")):{"subject":subject,"mirror":reflect}
                                    }),
                                )
                                .unwrap();
                                assert!(result.get("adjusted_figures").is_none());
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn move_pet_below_heart_without_touching_the_other_actors() {
        let original = recipe(960, 540, json!({})).unwrap();
        let result = recipe(960, 540, json!({"right_pet":{"bounds":[74,32,97,75]}})).unwrap();
        assert_eq!(result["adjusted_figures"], json!(["right_pet"]));
        for i in [0, 1, 2, 3, 5] {
            assert_eq!(result["steps"][i], original["steps"][i]);
        }
        let [l, t, r, b]: [f32; 4] =
            serde_json::from_value(result["steps"][4]["arguments"]["bounds"].clone()).unwrap();
        assert_eq!((l, r), (74., 97.));
        assert!(t > 32. && (b - t - 43.).abs() < 0.001);
    }

    #[test]
    fn actor_minimum_is_checked_after_reflow() {
        let edits = json!({"left_person":{"bounds":[5,40,12,80]}});
        assert!(recipe(960, 540, edits.clone()).is_ok());
        assert!(recipe(401, 400, edits)
            .unwrap_err()
            .to_string()
            .contains("32px"));
    }
}
