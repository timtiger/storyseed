//! Static, offline examples. Only the four drawing tools can appear in a recipe.
use super::{CanvasSize, CurvesArgs, DrawArgs, FigureArgs, SceneArgs, ServerState};
use anyhow::{Context, Result};
use storyseed_core::Canvas;
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Deserialize, JsonSchema)]
pub(super) struct HelpArgs {
    /// Return the source steps for one starter instead of the general manual.
    pub starter: Option<Starter>,
    /// Return only the design size and editable slots, omitting drawing commands.
    #[serde(default)]
    pub compact: bool,
    #[serde(flatten)]
    pub size: CanvasSize,
    /// Optional background to include in replay settings.
    pub background: Option<String>,
    #[serde(flatten)]
    pub edits: Overrides,
}

impl HelpArgs {
    pub fn recipe(&self, starter: Starter) -> Result<Value> {
        let page = starter.sized(&self.size)?;
        let mut recipe = page.instructions(self.compact, &self.edits)?;
        if let Some(bg) = &self.background {
            recipe["canvas"]["background"] = json!(bg);
        }
        Ok(recipe)
    }
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(super) enum Starter {
    Logo,
    Ui,
    Comic,
    Poster,
    Diagram,
    Chart,
    Product,
    Game,
    InkWash,
    Oil,
    Landscape,
    Architecture,
    Figure,
    Animal,
    Watercolor,
    StillLife,
    Graphite,
    Solids,
    Interior,
    Transport,
    Portrait,
    Food,
    Map,
    Education,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Tool {
    Draw,
    DrawScene,
    DrawCurves,
    DrawFigure,
}

#[derive(Deserialize, Serialize)]
struct Step {
    tool: Tool,
    arguments: Value,
}

pub(super) struct Page {
    starter: Starter,
    pub width: u32,
    pub height: u32,
    pub background: &'static str,
    source: &'static str,
    // Existing studies are one tool's arguments or a list of its calls.
    study: Option<Tool>,
}

impl Starter {
    fn responsive(self) -> bool {
        matches!(self, Self::Figure | Self::Architecture | Self::Landscape | Self::Game | Self::Interior | Self::Transport | Self::Portrait | Self::Logo | Self::Education | Self::Product | Self::Food | Self::Map | Self::Diagram | Self::Chart | Self::Comic | Self::Poster | Self::Ui)
    }

    pub fn sized(self, size: &CanvasSize) -> Result<Page> {
        let mut page = self.page();
        if size.specified() {
            anyhow::ensure!(self.responsive(), "only figure, architecture, landscape, game, interior, transport, portrait, logo, education, product, food, map, diagram, chart, comic, poster and ui accept sizing, omit width, height, resolution and portrait for this starter");
            let (w, h) = size.dimensions()?;
            anyhow::ensure!(w.min(h) >= 320 && w.max(h) * 2 <= w.min(h) * 5,
                "figure, architecture, landscape, game, interior, transport, portrait, logo, education, product, food, map, diagram, chart, comic, poster and ui need at least 320px per side and an aspect ratio between 2:5 and 5:2");
            (page.width, page.height) = (w, h);
        }
        Ok(page)
    }

    pub fn page(self) -> Page {
        macro_rules! page {
            ($w:literal, $h:literal, $bg:literal, $file:literal) => {
                Page {
                    starter: self,
                    width: $w,
                    height: $h,
                    background: $bg,
                    source: include_str!(concat!("starters/", $file, ".json")),
                    study: None,
                }
            };
            ($w:literal, $h:literal, $bg:literal, $file:literal, $tool:ident) => {
                Page {
                    starter: self,
                    width: $w,
                    height: $h,
                    background: $bg,
                    source: include_str!(concat!("../../../docs/examples/", $file, ".json")),
                    study: Some(Tool::$tool),
                }
            };
        }
        match self {
            Self::Logo => page!(640, 640, "#F6F3E8", "logo"),
            Self::Ui => page!(480, 800, "#F2F4EE", "ui"),
            Self::Comic => page!(960, 540, "#F8EED8", "comic"),
            Self::Poster => page!(720, 960, "#122D39", "poster"),
            Self::Diagram => page!(960, 540, "#F3F1E8", "diagram"),
            Self::Chart => page!(960, 540, "#142B38", "chart"),
            Self::Product => page!(720, 720, "#F7D196", "product"),
            Self::Game => page!(800, 480, "#162044", "game"),
            Self::InkWash => page!(900, 540, "#F6F1E6", "ink_wash"),
            Self::Oil => page!(800, 560, "#30404C", "oil"),
            Self::Solids => page!(800, 520, "#F3F0E8", "solids"),
            Self::Interior => page!(900, 640, "#F9DBAE", "interior"),
            Self::Transport => page!(960, 600, "#9ADBE1", "transport"),
            Self::Portrait => page!(640, 760, "#EB774E", "portrait"),
            Self::Food => page!(720, 720, "#153E46", "food"),
            Self::Map => page!(960, 640, "#F2EEDA", "map"),
            Self::Education => page!(960, 640, "#DFF4F7", "education"),
            Self::Landscape => page!(640, 420, "#FB9B70", "landscape"),
            Self::Architecture => page!(840, 480, "#F8C89F", "architecture"),
            Self::Figure => page!(960, 420, "#F9F1DE", "figure"),
            Self::Animal => page!(780, 780, "#FFF1D9", "fox", DrawCurves),
            Self::Watercolor => page!(660, 760, "#FFF9EE", "poppies", DrawCurves),
            Self::StillLife => page!(680, 540, "#FFF3DA", "still", DrawCurves),
            Self::Graphite => page!(960, 780, "#FFFFFF", "graphite-spacing-ginkgo", DrawCurves),
        }
    }
}

mod chart;
mod comic;
mod diagram;
mod education;
mod food;
mod game;
mod poses;
mod architecture;
mod landscape;
mod layout;
mod logo;
mod portrait;
mod route;
mod responsive;
mod transport;
mod interior;

#[derive(Debug, Default, Clone, Copy, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Anchor {
    Left,
    #[default]
    Center,
    Right,
}

type Fields<T> = std::collections::BTreeMap<String, T>;
type Labels = Fields<String>;

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub(super) struct Overrides {
    /// Game only. Choose the traveler's platform from 1 (start, default) to 4 (highest).
    #[serde(default)]
    #[schemars(range(min = 1, max = 4))]
    starter_platform: Option<u8>,
    /// Landscape only. Horizon height measured from the top as an integer percent (35-70).
    #[serde(default)]
    #[schemars(range(min = 35, max = 70))]
    starter_horizon: Option<u8>,
    /// Architecture only. One to three floors below the gable (default one).
    #[serde(default)]
    #[schemars(range(min = 1, max = 3))]
    starter_floors: Option<u8>,
    /// Figure only. 1-6 actions in reading order. Use a pose name or an object with pose, expression, mirror, color and skin.
    #[serde(default, deserialize_with = "poses::read_poses", skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Vec<poses::Action>", length(min = 1, max = 6))]
    starter_poses: Option<Vec<poses::Action>>,
    /// Position the portrait, van, sailboat or cabin horizontally.
    #[serde(default)]
    starter_anchor: Option<Anchor>,
    /// Food only. Up to six portions in clockwise order. Repeat for extra portions, [] for plain noodles.
    #[serde(default, deserialize_with = "food::read_toppings", skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Vec<food::Topping>", length(max = 6))]
    starter_toppings: Option<Vec<food::Topping>>,
    /// Map only. Either 2-10 stop names, or [name,x,y] stops with optional [x,y] bends.
    /// Coordinates run from 0 to 100, left to right and top to bottom. Schematic only.
    #[serde(default, deserialize_with = "route::read_route", skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Vec<route::Waypoint>", length(min = 2, max = 32))]
    starter_route: Option<Vec<route::Waypoint>>,
    /// Diagram only. 2-10 steps in order, each a title string or {"title":"...","detail":"..."}.
    #[serde(default, deserialize_with = "diagram::read_steps", skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Vec<diagram::Node>", length(min = 2, max = 10))]
    starter_steps: Option<Vec<diagram::Node>>,
    /// Chart only. 1-12 ordered [label, number] pairs. Signed decimals OK.
    /// Nonzero magnitudes 1e-9 through 1e12. Use starter_text for title and subtitle.
    #[serde(default, deserialize_with = "chart::read_data", skip_serializing_if = "Option::is_none")]
    #[schemars(with = "chart::Series", length(min = 1, max = 12))]
    starter_data: Option<chart::Series>,
    /// Words by slot. Call compact help for two_line_fields. Logo: set name and tagline to "" for the icon alone.
    #[serde(default)]
    starter_text: Labels,
    /// Named #RRGGBB colors. Use help with starter and compact:true to list slots.
    #[serde(default)]
    starter_colors: Labels,
    /// Comic slots: left_person, right_person, left_pet, right_pet.
    #[serde(default)]
    starter_figures: Fields<FigureEdit>,
}

#[derive(Debug, Default, Deserialize, JsonSchema, Serialize)]
#[serde(deny_unknown_fields)]
struct FigureEdit {
    /// Person: stand, wave, stride or jump. Pets sit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pose: Option<String>,
    /// smile, closed, surprised.
    #[serde(skip_serializing_if = "Option::is_none")]
    expression: Option<String>,
    /// Pets only: cat or fox.
    #[serde(skip_serializing_if = "Option::is_none")]
    subject: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mirror: Option<bool>,
    /// [left,top,right,bottom] as percentages of the original 960x540 comic, even when stacked.
    #[serde(skip_serializing_if = "Option::is_none")]
    bounds: Option<[f32; 4]>,
}

#[derive(Default, Serialize)]
struct Slots {
    #[serde(skip_serializing_if = "Option::is_none")]
    figure_layout: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    architecture_layout: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    landscape_layout: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    game_layout: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    interior_layout: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    transport_layout: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    portrait_layout: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    logo: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    education: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    starter_toppings: Option<Vec<food::Topping>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    food: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    starter_route: Option<Vec<route::Waypoint>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    map: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    starter_steps: Option<Vec<diagram::Node>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    diagram: Option<Value>,
    starter_text: Labels,
    starter_colors: Labels,
    starter_figures: Fields<Value>,
    two_line_fields: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    starter_data: Option<chart::Series>,
    #[serde(skip_serializing_if = "Option::is_none")]
    chart: Option<Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    adjusted_figures: Vec<String>,
}

fn known<T, U>(what: &str, edits: &Fields<T>, defaults: &Fields<U>) -> Result<()> {
    for key in edits.keys() {
        anyhow::ensure!(
            defaults.contains_key(key),
            "unknown {what} key {key}. Available keys: {:?}",
            defaults.keys()
        );
    }
    Ok(())
}

impl Overrides {
    pub(super) fn is_empty(&self) -> bool {
        self.starter_poses.is_none()
            && self.starter_floors.is_none()
            && self.starter_horizon.is_none()
            && self.starter_platform.is_none()
            && self.starter_anchor.is_none()
            && self.starter_toppings.is_none()
            && self.starter_data.is_none()
            && self.starter_route.is_none()
            && self.starter_steps.is_none()
            && self.starter_text.is_empty()
            && self.starter_colors.is_empty()
            && self.starter_figures.is_empty()
    }

    fn color_override(&self, key: &str) -> Result<Option<&str>> {
        let color = self.starter_colors.get(key).map(String::as_str);
        if let Some(hex) = color {
            anyhow::ensure!(
                hex.len() == 7 && hex.starts_with('#') && hex[1..].bytes().all(|b| b.is_ascii_hexdigit()),
                "starter_colors.{key} requires #RRGGBB"
            );
        }
        Ok(color)
    }

    fn color(&self, v: &mut Value, slots: &mut Slots) -> Result<()> {
        let Some(obj) = v.as_object_mut() else {
            return Ok(());
        };
        let Some(slot) = obj.remove("color_slot") else {
            return Ok(());
        };
        let key = slot.as_str().context("invalid color slot")?;
        let field = if obj.contains_key("fill") {
            "fill"
        } else {
            "color"
        };
        let original = obj
            .get(field)
            .and_then(Value::as_str)
            .context("missing slot color")?;
        let default = slots
            .starter_colors
            .entry(key.into())
            .or_insert_with(|| original.into());
        anyhow::ensure!(
            default == original,
            "inconsistent default for color slot {key}"
        );
        if let Some(color) = self.color_override(key)? {
            obj.insert(field.into(), json!(color));
        }
        Ok(())
    }

    fn figure(&self, args: &mut Value, slots: &mut Slots) -> Result<()> {
        let obj = args.as_object_mut().context("figure arguments")?;
        let Some(slot) = obj.get("figure_slot").cloned() else {
            return Ok(());
        };
        let key = slot.as_str().context("invalid figure slot")?;
        let pet = obj["subject"] != "person";
        let mut defaults =
            json!({"bounds":obj["bounds"], "expression":obj["expression"], "mirror":false});
        if pet {
            defaults["subject"] = obj["subject"].clone();
        } else {
            defaults["pose"] = obj["pose"].clone();
        }
        slots.starter_figures.insert(key.into(), defaults);
        if let Some(edit) = self.starter_figures.get(key) {
            if let Some(subject) = &edit.subject {
                anyhow::ensure!(
                    pet && matches!(subject.as_str(), "cat" | "fox"),
                    "only pet slots can switch between cat and fox"
                );
            }
            if let Some(pose) = &edit.pose {
                let valid = if pet {
                    matches!(pose.as_str(), "sit" | "坐")
                } else {
                    !matches!(pose.as_str(), "sit" | "坐")
                };
                anyhow::ensure!(valid, "starter_figures.{key} cannot use pose {pose}");
            }
            if let Some([l, t, r, b]) = edit.bounds {
                let (lo, hi) = if key.starts_with("left_") {
                    (3., 48.)
                } else {
                    (51., 97.)
                };
                anyhow::ensure!(
                    l >= lo
                        && r <= hi
                        && t >= 32.
                        && b <= 94.
                        && r > l && b > t,
                    "starter_figures.{key}.bounds must stay in [{lo},32,{hi},94] in original design percent"
                );
            }
            // Only this typed subset may reach draw_figure. Never forward arbitrary tool flags.
            let Value::Object(patch) = serde_json::to_value(edit)? else {
                unreachable!()
            };
            obj.extend(patch);
        }
        Ok(())
    }

    fn label(&self, command: &mut Value, slots: &mut Slots, page: &Page) -> Result<Option<Value>> {
        let Some(obj) = command.as_object_mut() else {
            return Ok(None);
        };
        let Some(slot) = obj.remove("slot") else {
            return Ok(None);
        };
        let key = slot.as_str().context("invalid text slot")?;
        let mut width: f32 = serde_json::from_value(obj.remove("slot_width").context("slot width")?)?;
        if matches!(page.starter, Starter::Comic) {
            width *= comic::Panel::new(page, false).text_width_factor();
        }
        let two_lines = obj
            .remove("two_lines")
            .map(serde_json::from_value)
            .transpose()?;
        if two_lines.is_some() {
            slots.two_line_fields.push(key.into());
        }
        let original = obj["text"].as_str().context("slot text")?;
        anyhow::ensure!(
            slots
                .starter_text
                .insert(key.into(), original.into())
                .is_none(),
            "duplicate text slot {key}"
        );
        let text = match self.starter_text.get(key) {
            Some(text) => text.as_str(),
            // Default text also needs fitting when its column narrows.
            None if matches!(page.starter, Starter::Education | Starter::Logo) => &slots.starter_text[key],
            None => return Ok(None),
        };
        layout::fit(command, key, text, width, two_lines)
    }

    fn apply(&self, steps: &mut [Step], page: &Page) -> Result<Slots> {
        let mut slots = Slots::default();
        for step in steps {
            let args = &mut step.arguments;
            let field = match step.tool {
                Tool::Draw => "commands",
                Tool::DrawScene => "objects",
                Tool::DrawCurves => "strokes",
                Tool::DrawFigure => {
                    self.color(args, &mut slots)?;
                    self.figure(args, &mut slots)?;
                    continue;
                }
            };
            if let Some(items) = args.get_mut(field).and_then(Value::as_array_mut) {
                let mut i = 0;
                while i < items.len() {
                    self.color(&mut items[i], &mut slots)?;
                    if matches!(step.tool, Tool::Draw) {
                        if let Some(second) = self.label(&mut items[i], &mut slots, page)? {
                            i += 1;
                            items.insert(i, second);
                        }
                    }
                    i += 1;
                }
            }
        }
        known("starter_text", &self.starter_text, &slots.starter_text)?;
        known(
            "starter_colors",
            &self.starter_colors,
            &slots.starter_colors,
        )?;
        known(
            "starter_figures",
            &self.starter_figures,
            &slots.starter_figures,
        )?;
        Ok(slots)
    }
}
impl Page {
    fn steps(&self, id: &str, edits: &Overrides) -> Result<(Vec<Step>, Slots)> {
        anyhow::ensure!(edits.starter_platform.is_none() || matches!(self.starter, Starter::Game), "starter_platform requires starter game");
        anyhow::ensure!(edits.starter_poses.is_none() || matches!(self.starter, Starter::Figure), "starter_poses requires starter figure");
        anyhow::ensure!(edits.starter_floors.is_none() || matches!(self.starter, Starter::Architecture), "starter_floors requires starter architecture");
        anyhow::ensure!(edits.starter_horizon.is_none() || matches!(self.starter, Starter::Landscape), "starter_horizon requires starter landscape");
        anyhow::ensure!(edits.starter_anchor.is_none() || matches!(self.starter, Starter::Portrait | Starter::Transport | Starter::Landscape | Starter::Architecture), "starter_anchor requires starter portrait, transport, landscape or architecture");
        anyhow::ensure!(edits.starter_toppings.is_none() || matches!(self.starter, Starter::Food), "starter_toppings requires starter food");
        anyhow::ensure!(edits.starter_route.is_none() || matches!(self.starter, Starter::Map), "starter_route requires starter map");
        anyhow::ensure!(edits.starter_steps.is_none() || matches!(self.starter, Starter::Diagram), "starter_steps requires starter diagram");
        if matches!(self.starter, Starter::Chart) {
            return chart::recipe(self, id, edits);
        }
        anyhow::ensure!(edits.starter_data.is_none(), "starter_data requires starter chart");
        if matches!(self.starter, Starter::Diagram) {
            return diagram::recipe(self, id, edits);
        }
        if matches!(self.starter, Starter::Map) {
            return route::recipe(self, id, edits);
        }
        if matches!(self.starter, Starter::Food) {
            return food::recipe(self, id, edits);
        }
        if matches!(self.starter, Starter::Education) {
            return education::recipe(self, id, edits);
        }
        if matches!(self.starter, Starter::Figure) {
            return poses::recipe(self, id, edits);
        }
        if matches!(self.starter, Starter::Architecture) {
            return architecture::recipe(self, id, edits);
        }
        if matches!(self.starter, Starter::Landscape) {
            return landscape::recipe(self, id, edits);
        }
        if matches!(self.starter, Starter::Game) {
            return game::recipe(self, id, edits);
        }
        if matches!(self.starter, Starter::Interior) {
            return interior::recipe(self, id, edits);
        }
        if matches!(self.starter, Starter::Logo) {
            return logo::recipe(self, id, edits);
        }
        let mut steps: Vec<Step> = if let Some(tool) = self.study {
            let calls = match serde_json::from_str(self.source)? {
                Value::Array(list) => list,
                single => vec![single],
            };
            calls
                .into_iter()
                .map(|arguments| Step { tool, arguments })
                .collect()
        } else {
            serde_json::from_str(self.source)?
        };
        anyhow::ensure!(!steps.is_empty(), "empty starter");
        for step in &mut steps {
            let args = step
                .arguments
                .as_object_mut()
                .context("expected drawing arguments")?;
            args.insert("composition_id".into(), json!(id));
        }
        if matches!(self.starter, Starter::Transport) {
            return transport::recipe(self, steps, edits);
        }
        let mut defaults = edits.apply(&mut steps, self)?;
        if matches!(self.starter, Starter::Portrait) {
            defaults.portrait_layout = Some(portrait::arrange(self, &mut steps, edits.starter_anchor.unwrap_or_default())?);
        } else if matches!(self.starter, Starter::Comic) {
            defaults.adjusted_figures = comic::arrange(self, &mut steps)?;
        } else if self.starter.responsive() {
            responsive::arrange(self, &mut steps)?;
        }
        Ok((steps, defaults))
    }

    pub fn instructions(&self, compact: bool, edits: &Overrides) -> Result<Value> {
        let (steps, defaults) = self.steps("YOUR_ID", edits)?;
        let mut result = serde_json::to_value(&defaults)?;
        result["canvas"] =
            json!({"width":self.width,"height":self.height,"background":self.background});
        result["customize"] = json!("Use any subset of these defaults with name and starter in create_composition. Colors use #RRGGBB.");
        if self.starter.responsive() {
            result["sizing"] = json!("width + height or resolution + optional portrait. Minimum side 320px, aspect ratio 2:5 to 5:2. Use the same settings in help and create_composition.");
        }
        if !defaults.starter_figures.is_empty() {
            result["figure_options"] = json!({
                "pose":["stand","wave","stride","jump"], "pet":["cat","fox"],
                "expression":["smile","closed","surprised"],
                "layout": if self.width <= self.height { "left above right" } else { "left beside right" },
                "bounds":"Use original 960x540 design percentages within [3,32,48,94] or [51,32,97,94]. Minimum 32px after layout. Inspect steps for output page bounds and adjusted_figures for automatic shifts."
            });
        }
        if !compact {
            result["usage"] = json!("Steps include requested edits. Add name to canvas, call create_composition without starter, then replace YOUR_ID with its composition_id in each step.");
            result["steps"] = serde_json::to_value(steps)?;
        }
        Ok(result)
    }

    pub fn paint(&self, canvas: &mut Canvas, state: &ServerState, edits: &Overrides) -> Result<()> {
        for step in self.steps(&canvas.id, edits)?.0 {
            let args = step.arguments;
            match step.tool {
                Tool::Draw => {
                    let draw: DrawArgs = serde_json::from_value(args)?;
                    canvas.apply_group(&state.draw_commands(&draw.commands)?)?;
                }
                Tool::DrawScene => {
                    serde_json::from_value::<SceneArgs>(args)?.run(canvas)?;
                }
                Tool::DrawCurves => {
                    serde_json::from_value::<CurvesArgs>(args)?.run(canvas)?;
                }
                Tool::DrawFigure => {
                    serde_json::from_value::<FigureArgs>(args)?.run(canvas)?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CreateCompositionArgs;

    #[test]
    fn starter_rejects_conflicting_size_and_unknown_names() {
        for mut args in [
            json!({"width":1,"height":2}),
            json!({"resolution":"4k"}),
            json!({"portrait":true}),
        ] {
            args["name"] = json!("example");
            args["starter"] = json!("graphite");
            let parsed: CreateCompositionArgs = serde_json::from_value(args).unwrap();
            assert!(parsed.dimensions().is_err());
        }
        assert!(serde_json::from_value::<HelpArgs>(json!({"starter":"../logo"})).is_err());
    }

    #[test]
    fn create_and_help_agree_on_responsive_sizes_and_rejections() {
        for name in ["figure", "architecture", "landscape", "game", "interior", "transport", "portrait", "logo", "education", "product", "food", "map", "diagram", "chart", "comic", "poster", "ui"] {
            for (mut args, expected) in [
                (json!({"resolution":"8k"}), Some((7680, 4320))),
                (json!({"resolution":"4k","portrait":true}), Some((2160, 3840))),
                (json!({"width":600,"height":600}), Some((600, 600))),
                (json!({"width":320,"height":800}), Some((320, 800))),
                (json!({"width":801,"height":320}), None),
                (json!({"width":319,"height":320}), None),
                (json!({"width":8193,"height":4320}), None),
                (json!({"width":640}), None),
                (json!({"portrait":true}), None),
                (json!({"resolution":"2k","height":1440}), None),
            ] {
                args["starter"] = json!(name);
                args["name"] = json!("test");
                let create: CreateCompositionArgs = serde_json::from_value(args.clone()).unwrap();
                let help: HelpArgs = serde_json::from_value(args).unwrap();
                assert_eq!(create.dimensions().ok(), expected);
                let recipe = help.recipe(help.starter.unwrap());
                assert_eq!(recipe.is_ok(), expected.is_some());
                if let Some((w, h)) = expected {
                    let recipe = recipe.unwrap();
                    assert_eq!(recipe["canvas"]["width"], w);
                    assert_eq!(recipe["canvas"]["height"], h);
                    for cmd in recipe["steps"][0]["arguments"]["commands"].as_array().unwrap() {
                        assert!(cmd.get("block").is_none());
                        serde_json::from_value::<storyseed_core::DrawCommand>(cmd.clone()).unwrap();
                    }
                }
            }
        }
    }

    #[test]
    fn product_wraps_brand_and_caption_without_losing_text() -> Result<()> {
        let page = Starter::Product.page();
        let slots = page.instructions(true, &Overrides::default())?;
        assert_eq!(slots["two_line_fields"], json!(["name", "caption"]));
        for brand in ["山野果园鲜榨柑橘", "South Coast Citrus", "橙光\n果园"] {
            let edits = serde_json::from_value(json!({"starter_text":{
                "name":brand, "caption":"First harvest\n250 mL"
            }}))?;
            let recipe = page.instructions(false, &edits)?;
            let lines: Vec<_> = recipe["steps"][0]["arguments"]["commands"]
                .as_array().unwrap().iter().filter_map(|cmd| cmd["text"].as_str()).collect();
            assert_eq!(lines.len(), 5);
            assert_eq!(lines[..2].concat().replace(' ', ""), brand.replace([' ', '\n'], ""));
            assert_eq!(&lines[3..], ["First harvest", "250 mL"]);
        }
        Ok(())
    }

    #[test]
    fn product_scales_short_copy_and_bounds_long_copy() -> Result<()> {
        for (w, h) in [(960, 540), (540, 960), (320, 800), (800, 320)] {
            for caption in ["FIRST HARVEST", "山野果园的夏日鲜榨果汁与风味饮品限定礼盒"] {
                let args: HelpArgs = serde_json::from_value(json!({
                    "starter":"product", "width":w, "height":h, "starter_text":{"caption":caption}
                }))?;
                let recipe = args.recipe(Starter::Product)?;
                let line = recipe["steps"][0]["arguments"]["commands"].as_array().unwrap()
                    .iter().find(|c| c["text"] == caption).unwrap();
                let size = line["font_size"].as_f64().unwrap() as f32;
                let width = Canvas::measure_text_width_str(caption, size, true);
                assert!(width < w as f32 * if w > h { 0.40 } else { 0.83 });
                if caption.is_ascii() {
                    assert!(size >= w.min(h) as f32 * 0.037);
                }
            }
        }
        Ok(())
    }

    #[test]
    fn product_rejects_overflow_before_painting() {
        for fields in [
            json!({"name":"超长".repeat(40)}), json!({"name":"a\nb\nc"}),
            json!({"flavor":"a\nb"}), json!({"caption":"x".repeat(180)}),
        ] {
            let edits = serde_json::from_value(json!({"starter_text":fields})).unwrap();
            assert!(Starter::Product.page().instructions(true, &edits).is_err());
        }
    }

    #[test]
    fn food_menu_accepts_plain_and_double_portions() {
        let page = Starter::Food.page();
        let sample = page.instructions(true, &Overrides::default()).unwrap();
        assert_eq!(sample["food"]["choices"].as_array().unwrap().len(), 8);
        for items in [json!([]), json!(["egg", "egg"]), sample["starter_toppings"].clone()] {
            let edits = serde_json::from_value(json!({"starter_toppings":items})).unwrap();
            let result = page.instructions(false, &edits).unwrap();
            assert_eq!(result["starter_toppings"], items);
            assert_eq!(result["food"]["portions"].as_array().unwrap().len(), items.as_array().unwrap().len());
            assert!(Starter::Map.page().instructions(true, &edits).is_err());
        }
    }

    #[test]
    fn food_rejects_invalid_menus_and_unrelated_edits() {
        for items in [json!(null), json!(["unknown"]), json!("egg"), json!(vec!["egg"; 7])] {
            let edits = serde_json::from_value(json!({"starter_toppings":items}));
            if let Ok(edits) = edits {
                assert!(Starter::Food.page().instructions(true, &edits).is_err());
            }
        }
        let args: CreateCompositionArgs = serde_json::from_value(
            json!({"name":"plain","width":600,"height":600,"starter_toppings":[]})
        ).unwrap();
        assert!(args.dimensions().is_err());
        let edits = serde_json::from_value(json!({"starter_data":[["A",2]]})).unwrap();
        assert!(Starter::Food.page().instructions(true, &edits).is_err());
    }

    #[test]
    fn instructions_are_editable_and_target_only_the_new_canvas() {
        let page = Starter::Comic.page();
        let recipe = page.instructions(false, &Overrides::default()).unwrap();
        let steps = recipe["steps"].as_array().unwrap();
        assert!(steps.len() > 1);
        assert!(steps
            .iter()
            .all(|s| s["arguments"]["composition_id"] == "YOUR_ID"));
        for step in page.steps("cmp_019", &Overrides::default()).unwrap().0 {
            assert_eq!(step.arguments["composition_id"], "cmp_019");
        }
    }

    #[test]
    fn fitted_text_uses_the_renderers_mixed_font_width() {
        let page = Starter::Comic.page();
        let title = "周末要不要一起去看海边的日出？";
        let labels = Overrides {
            starter_text: Labels::from([("left".to_owned(), title.to_owned())]),
            ..Default::default()
        };
        let (steps, defaults) = page.steps("id", &labels).unwrap();
        assert_eq!(defaults.starter_text.len(), 2);
        let commands = steps[0].arguments["commands"].as_array().unwrap();
        let left = commands.iter().find(|c| c["text"] == title).unwrap();
        let size = left["font_size"].as_u64().unwrap() as f32;
        assert!((14.0..28.0).contains(&size));
        assert!(Canvas::measure_text_width_str(title, size, true) <= 310.0);
        assert!(commands
            .iter()
            .all(|c| c.get("slot").is_none() && c.get("slot_width").is_none()));
        assert!(commands
            .iter()
            .any(|c| c["text"] == defaults.starter_text["right"]));
    }

    #[test]
    fn reject_bad_overrides_before_drawing() {
        let page = Starter::Comic.page();
        for (key, value) in [
            ("left", "字".repeat(50)),
            ("right", "a\nb\nc".into()),
            ("typo", "x".into()),
        ] {
            assert!(page
                .steps(
                    "id",
                    &Overrides {
                        starter_text: Labels::from([(key.into(), value)]),
                        ..Default::default()
                    }
                )
                .is_err());
        }
        let args: CreateCompositionArgs = serde_json::from_value(json!({
            "name":"blank","width":480,"height":320,"starter_text":{"title":"x"}
        }))
        .unwrap();
        assert!(args.dimensions().is_err());
    }

    #[test]
    fn comic_edits_preserve_grouped_colors_and_do_not_leak_metadata() {
        let edits: Overrides = serde_json::from_value(json!({
            "starter_colors":{"coat":"#214365"},
            "starter_figures":{"right_person":{"pose":"stride","mirror":true},"left_pet":{"subject":"fox"}},
            "starter_text":{"right":"山上风大，记得带好围巾，日落之前我们就回来。"}
        })).unwrap();
        let recipe = Starter::Comic.page().instructions(false, &edits).unwrap();
        let steps = recipe["steps"].as_array().unwrap();
        let args = |i: usize| &steps[i]["arguments"];
        assert_eq!(args(1)["color"], "#214365");
        assert_eq!(args(2)["color"], "#214365");
        assert_eq!(args(1)["pose"], "wave");
        assert_eq!(args(2)["pose"], "stride");
        assert_eq!(args(3)["subject"], "fox");
        assert_eq!(args(4)["subject"], "cat");
        assert_eq!(
            args(0)["commands"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|c| c["type"] == "text")
                .count(),
            3
        );
        for i in 1..=4 {
            serde_json::from_value::<FigureArgs>(args(i).clone()).unwrap();
        }
    }

    #[test]
    fn invalid_edits_cannot_change_the_target_or_escape_a_panel() {
        for changes in [
            json!({"starter_figures":{"left_person":{"bounds":[4,12,34,94]}}}),
            json!({"starter_figures":{"left_pet":{"pose":"jump"}}}),
            json!({"starter_figures":{"right_person":{"subject":"fox"}}}),
            json!({"starter_figures":{"right_person":{"bounds":[4,32,34,92]}}}),
            json!({"starter_colors":{"coat":"blue"}}),
            json!({"starter_colors":{"typo":"#FFEEDD"}}),
            json!({"starter_figures":{"typo":{}}}),
        ] {
            let edits = serde_json::from_value(changes).unwrap();
            assert!(Starter::Comic.page().instructions(true, &edits).is_err());
        }
        assert!(serde_json::from_value::<Overrides>(
            json!({"starter_figures":{"left_pet":{"composition_id":"another"}}})
        )
        .is_err());
    }

    #[test]
    fn built_in_commands_support_group_undo() {
        let page = Starter::Logo.page();
        let mut c = Canvas::new(page.width, page.height, 72, Some(page.background)).unwrap();
        let blank = c.render();
        page.paint(&mut c, &ServerState::default(), &Overrides::default())
            .unwrap();
        let drawn = c.render();
        assert_ne!(drawn, blank);
        c.undo(1).unwrap();
        assert_eq!(c.render(), blank);
        c.redo(1).unwrap();
        assert_eq!(c.render(), drawn);
    }
}
