//! Top-down noodle bowl. All ingredient artwork fits an 80-unit radius.
use super::{responsive::Placement, Overrides, Page, Slots, Step, Tool};
use anyhow::{ensure, Context, Result};
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

#[derive(
    Clone, Copy, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq, PartialOrd, Ord,
)]
#[serde(rename_all = "snake_case")]
pub(super) enum Topping {
    Egg,
    Pork,
    Scallion,
    Nori,
    Mushroom,
    Corn,
    Tomato,
    Tofu,
}

pub(super) fn read_toppings<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<Vec<Topping>>, D::Error> {
    Vec::deserialize(d).map(Some)
}

#[derive(Deserialize)]
struct Menu {
    sample: Vec<Topping>,
    shadow: Value,
    bowl: Vec<Value>,
    noodles: Vec<Value>,
    chopsticks: Vec<Value>,
    sauce: Vec<Value>,
    toppings: BTreeMap<Topping, Vec<Value>>,
}

fn place(commands: &mut [Value], pin: &Placement) -> Result<()> {
    for cmd in commands {
        pin.apply(cmd)?;
    }
    Ok(())
}

fn draw(id: &str, commands: Vec<Value>) -> Step {
    Step {
        tool: Tool::Draw,
        arguments: json!({"composition_id":id,"commands":commands}),
    }
}

// Across the long axis, reserve a strip for chopsticks and a dipping dish.
// Keep the food upright even when the place setting moves below the bowl.
struct Setting {
    center: (f64, f64),
    scale: f64,
    table: Vec<Value>,
}

fn setting(page: &Page, menu: &mut Menu) -> Result<Setting> {
    let (w, h) = (page.width as f64, page.height as f64);
    let scale = w.min(h) / 720.;
    let span = w.max(h) / scale;
    if w.max(h) * 5. < w.min(h) * 7. {
        let center = (w / 2. - 20. * scale, h / 2. - 5. * scale);
        place(
            &mut menu.chopsticks,
            &Placement::pin((340., 355.), center, scale),
        )?;
        return Ok(Setting {
            center,
            scale,
            table: std::mem::take(&mut menu.chopsticks),
        });
    }
    let at = |u: f64, v: f64| {
        if w > h {
            (u * scale, v * scale)
        } else {
            (v * scale, u * scale)
        }
    };
    let extra = span - 1008.;
    let center = at(332. + extra * 0.25, 350.);
    let sauce = at(span - 141. - extra * 0.25, 296.);
    let dish_scale = (1. + extra / 850.).min(1.6) * scale;
    place(
        &mut menu.sauce,
        &Placement::pin((0., 0.), sauce, dish_scale),
    )?;
    let mut table = std::mem::take(&mut menu.sauce);
    let rail = 672. + extra * 0.4;
    for u in [rail, rail + 33.] {
        let (x1, y1) = at(u + 12., 60.);
        let (x2, y2) = at(u - 12., 660.);
        let (x3, y3) = at(u + 7., 185.);
        table.push(json!({"type":"line","x1":x1,"y1":y1,"x2":x2,"y2":y2,"width":16.*scale,"color":"#B86337","color_slot":"chopsticks"}));
        table.push(json!({"type":"line","x1":x1,"y1":y1,"x2":x3,"y2":y3,"width":16.*scale,"color":"#FBB955"}));
    }
    Ok(Setting {
        center,
        scale,
        table,
    })
}

pub(super) fn recipe(page: &Page, id: &str, edits: &Overrides) -> Result<(Vec<Step>, Slots)> {
    let mut menu: Menu = serde_json::from_str(page.source)?;
    let Setting {
        center,
        scale,
        mut table,
    } = setting(page, &mut menu)?;
    let toppings = edits.starter_toppings.as_ref().unwrap_or(&menu.sample);
    let count = toppings.len();
    ensure!(count <= 6, "starter_toppings accepts at most 6 portions");
    let bowl = Placement::pin((340., 355.), center, scale);
    bowl.apply(&mut menu.shadow)?;
    table.insert(0, menu.shadow);
    place(&mut menu.bowl, &bowl)?;
    table.append(&mut menu.bowl);
    place(&mut menu.noodles, &bowl)?;
    let mut steps = vec![
        draw(id, table),
        Step {
            tool: Tool::DrawCurves,
            arguments: json!({
                "composition_id":id,"units":"px","antialias":true,"strokes":menu.noodles
            }),
        },
    ];
    // (distance from center, bounding radius). Leave a gap between neighbors
    // and keep the outer edge inside the broth, even for six equal portions.
    let (ring, radius) = [
        (0., 0.),
        (0., 118.),
        (91., 86.),
        (108., 87.),
        (123., 82.),
        (133., 72.),
        (142., 66.),
    ][count];
    let mut portions = Vec::new();
    for (i, item) in toppings.iter().enumerate() {
        let angle = TAU * (i as f64 / count as f64 - 0.32);
        let x = center.0 + scale * ring * angle.cos();
        let y = center.1 + scale * ring * angle.sin();
        let mut art = menu
            .toppings
            .get(item)
            .context("missing ingredient artwork")?
            .clone();
        place(
            &mut art,
            &Placement::pin((0., 0.), (x, y), scale * radius / 80.),
        )?;
        steps.push(draw(id, art));
        portions.push(json!([x, y, scale * radius]));
    }
    let mut slots = edits.apply(&mut steps, page)?;
    slots.starter_toppings = Some(toppings.clone());
    slots.food = Some(json!({
        "choices":menu.toppings.keys().collect::<Vec<_>>(),
        "bowl":[center.0,center.1,277.*scale],
        "portions":portions,
        "units":"[cx,cy,radius] in pixels, clockwise. Up to 6, repeat for extra portions, [] for plain."
    }));
    Ok((steps, slots))
}
