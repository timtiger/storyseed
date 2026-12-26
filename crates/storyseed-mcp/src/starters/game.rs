//! Static platform scene. The projected route and the sprite feet share integer landing points.
use super::{responsive::Placement, Overrides, Page, Slots, Step, Tool};
use anyhow::{ensure, Result};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
struct Art {
    castle: Vec<Value>,
    moon: Vec<String>,
    hero: Vec<String>,
    gem: Vec<String>,
}

type Paint = (&'static str, &'static str);
const STAR: Paint = ("star", "#FFF4D9");
const SHADOW: Paint = ("shadow", "#101931");
const SUNSET: Paint = ("horizon", "#FFA383");

// Snap both edges, not the width, so adjoining blocks have no hairline gaps.
fn block(out: &mut Vec<Value>, x: f64, y: f64, w: f64, h: f64, (slot, color): Paint) {
    out.push(json!({"type":"rect","x":x.round(),"y":y.round(),
        "width":(x+w).round()-x.round(),"height":(y+h).round()-y.round(),
        "fill":color,"color_slot":slot}));
}

fn sprite(
    out: &mut Vec<Value>,
    rows: &[String],
    cx: f64,
    bottom: f64,
    p: f64,
    mirror: bool,
) -> Result<()> {
    for (i, row) in rows.iter().enumerate() {
        let y = bottom - (rows.len() - i) as f64 * p;
        let mut start = 0;
        // Merge runs so a row of pixels stays editable as a few native rectangles.
        while start < row.len() {
            let key = row.as_bytes()[start];
            let mut end = start + 1;
            while end < row.len() && row.as_bytes()[end] == key {
                end += 1;
            }
            if key != b'.' {
                let paint = match key {
                    b'y' => ("hood", "#FFCF54"),
                    b'o' => ("boots", "#DB6C37"),
                    b'k' => ("mask", "#251D3B"),
                    b'r' => ("scarf", "#FF554B"),
                    b'w' => STAR,
                    b'g' => ("gem", "#64FFF2"),
                    b'm' => ("moon", "#FFEEB5"),
                    _ => anyhow::bail!("unknown game sprite color"),
                };
                let col = if mirror { row.len() - end } else { start };
                let x = cx + (col as f64 - row.len() as f64 / 2.) * p;
                block(out, x, y, (end - start) as f64 * p, p, paint);
            }
            start = end;
        }
    }
    Ok(())
}

struct Stage {
    w: f64,
    h: f64,
    pixel: f64,
    horizon: f64,
    climb: bool,
    landings: [[f64; 2]; 4],
    span: f64,
}

impl Stage {
    fn new(w: f64, h: f64) -> Self {
        let climb = w < 1.2 * h;
        let (points, pixel, span, horizon) = if climb {
            (
                [(0.205, 0.89), (0.69, 0.75), (0.30, 0.61), (0.795, 0.47)],
                (w / 76.).min(h / 100.),
                0.31 * w,
                0.415 * h,
            )
        } else {
            (
                [
                    (0.135, 0.85),
                    (0.385, 0.775),
                    (0.615, 0.705),
                    (0.865, 0.635),
                ],
                (w / 116.).min(h / 98.),
                0.186 * w,
                0.545 * h,
            )
        };
        Self {
            w,
            h,
            climb,
            pixel,
            horizon: horizon.round(),
            span: (span / 2.).round() * 2.,
            landings: points.map(|(x, y)| [(x * w).round(), (y * h).round()]),
        }
    }

    fn sky(&self, moon: &[String]) -> Result<Vec<Value>> {
        let (w, h, p) = (self.w, self.horizon, self.pixel);
        let mut out = vec![];
        for (i, paint) in [
            ("dusk", "#263862"),
            ("sky", "#3E5082"),
            ("mist", "#675B91"),
            ("glow", "#AB7892"),
            SUNSET,
        ]
        .into_iter()
        .enumerate()
        {
            block(&mut out, 0., (i + 1) as f64 * h / 6., w, h / 6., paint);
        }
        for (x, y, size) in [
            (0.07, 0.24, 1.),
            (0.135, 0.55, 0.55),
            (0.244, 0.13, 0.65),
            (0.32, 0.345, 1.),
            (0.38, 0.19, 0.45),
            (0.61, 0.105, 0.72),
            (0.686, 0.43, 0.6),
            (0.908, 0.12, 0.7),
            (0.94, 0.56, 1.),
        ] {
            let r = p * size;
            block(&mut out, x * w - 1.5 * r, y * h - 0.5 * r, 3. * r, r, STAR);
            block(&mut out, x * w - 0.5 * r, y * h - 1.5 * r, r, 3. * r, STAR);
        }
        let unit = (w * 0.011).min(h * 0.023);
        sprite(&mut out, moon, w * 0.805, h * 0.45, unit, false)?;
        // The hills stay behind the castle even when its silhouette moves to the left.
        for (x, height) in [
            (0.03, 0.20),
            (0.2, 0.34),
            (0.34, 0.21),
            (0.56, 0.25),
            (0.745, 0.31),
            (0.93, 0.22),
        ] {
            for j in 0..6 {
                let rise = height * h * (1. - j as f64 / 6.);
                let radius = w * (0.037 + 0.02 * j as f64);
                let left = (x * w - radius).max(0.);
                block(
                    &mut out,
                    left,
                    h - rise,
                    (x * w + radius).min(w) - left,
                    rise,
                    ("stone", "#313961"),
                );
            }
        }
        Ok(out)
    }

    fn lake(&self, castle: &mut [Value]) -> Result<Vec<Value>> {
        let (w, h, p, y) = (self.w, self.h, self.pixel, self.horizon);
        let cx = if self.climb { w * 0.455 } else { w * 0.5 };
        let s = (y / 355.).min(w / 875.);
        let frame = Placement::pin((404., 366.), (cx, y), s);
        for cmd in castle.iter_mut() {
            frame.apply(cmd)?;
        }
        let mut out = castle.to_vec();
        block(&mut out, 0., y, w, h - y, ("water", "#354170"));
        // Break up the reflections without introducing randomness into project replay.
        for i in 0..32 {
            let x = ((i * 37) % 91) as f64 * 0.01 * w;
            let top = y + (h - y) * (0.06 + ((i * 17 + (i % 7) * 13) % 89) as f64 * 0.01);
            block(
                &mut out,
                x,
                top,
                (0.024 + 0.013 * (i % 5) as f64) * w,
                p * 0.57,
                ("waves", "#586198"),
            );
        }
        for (i, width) in [46., 23., 38., 15., 27., 11., 18., 6.]
            .into_iter()
            .enumerate()
        {
            let offset = if i % 2 == 0 { 2. } else { -4. };
            block(
                &mut out,
                cx + (offset - width / 2.) * s,
                y + (i as f64 * 8. + 3.) * s,
                width * s,
                3. * s,
                ("lights", "#FBB955"),
            );
        }
        // The fourth landing needs more negative space on the right.
        for (u, factor) in [
            (0.04, 0.43),
            (0.099, 0.32),
            (0.16, 0.19),
            (0.926, 0.115),
            (0.953, 0.243),
            (0.98, 0.385),
        ] {
            let x = u * w;
            let size = (h * factor).min(w * factor * 0.86);
            let base = y + 0.075 * (h - y);
            block(
                &mut out,
                x - p,
                base - size * 0.55,
                2. * p,
                size * 0.55,
                SHADOW,
            );
            for j in 0..7 {
                let r = size * (0.025 + 0.026 * j as f64);
                let left = (x - r).max(0.);
                block(
                    &mut out,
                    left,
                    base - size * (1. - j as f64 * 0.12),
                    (x + r).min(w) - left,
                    size * 0.13,
                    SHADOW,
                );
            }
        }
        Ok(out)
    }

    fn islands(&self) -> Vec<Value> {
        let mut out = vec![];
        let p = self.pixel;
        let w = self.span;
        for (i, [cx, y]) in self.landings.into_iter().enumerate() {
            let x = cx - w / 2.;
            for (offset, depth, frac) in [(1., 3., 0.92), (4., 1.5, 0.73), (5.5, 1.5, 0.42)] {
                block(
                    &mut out,
                    cx - frac * w / 2.,
                    y + p * offset,
                    frac * w,
                    depth * p,
                    SHADOW,
                );
            }
            for j in 0..5 {
                let col = x + w * (0.13 + j as f64 * 0.155);
                let height = [1., 2.5, 1.5, 3., 1.][(j + 2 * i) % 5];
                block(
                    &mut out,
                    col,
                    y + p * 2.,
                    p * 1.55,
                    height * p,
                    ("rock", "#514268"),
                );
            }
            block(&mut out, x, y, w, p * 2., ("moss", "#228578"));
            block(&mut out, x, y, w, p, ("grass", "#93E899"));
            for t in [0.095, 0.83] {
                block(
                    &mut out,
                    x + t * w,
                    y - 1.5 * p,
                    p,
                    1.5 * p,
                    ("grass", "#93E899"),
                );
                block(&mut out, x + t * w + p, y - p, p, p, ("moss", "#228578"));
            }
        }
        out
    }
}

pub(super) fn recipe(page: &Page, id: &str, edits: &Overrides) -> Result<(Vec<Step>, Slots)> {
    let platform = edits.starter_platform.unwrap_or(1);
    ensure!(
        (1..=4).contains(&platform),
        "starter_platform must be 1 to 4"
    );
    let mut art: Art = serde_json::from_str(page.source)?;
    let stage = Stage::new(page.width as f64, page.height as f64);
    let mut sprites = vec![];
    for (i, [cx, y]) in stage.landings.into_iter().enumerate() {
        if i + 1 == platform as usize {
            sprite(
                &mut sprites,
                &art.hero,
                cx,
                y,
                stage.pixel,
                stage.climb && i == 1,
            )?;
        } else {
            sprite(
                &mut sprites,
                &art.gem,
                cx,
                y - 4. * stage.pixel,
                stage.pixel,
                false,
            )?;
        }
    }
    let mut steps = [
        stage.sky(&art.moon)?,
        stage.lake(&mut art.castle)?,
        stage.islands(),
        sprites,
    ]
    .into_iter()
    .map(|commands| Step {
        tool: Tool::Draw,
        arguments: json!({"composition_id":id,"commands":commands}),
    })
    .collect::<Vec<_>>();
    let mut slots = edits.apply(&mut steps, page)?;
    slots.game_layout = Some(
        json!({"starter_platform":platform,"landings":stage.landings,
        "platform_width":stage.span,"climb":stage.climb,"pixel":stage.pixel}),
    );
    Ok((steps, slots))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::starters::Starter;

    #[test]
    fn platform_choice_is_validated_and_specific_to_game() {
        for index in [0, 1, 2, 3, 4, 5, 255] {
            let edits = Overrides {
                starter_platform: Some(index),
                ..Default::default()
            };
            assert!(!edits.is_empty());
            assert!(Starter::Interior.page().steps("id", &edits).is_err());
            let result = Starter::Game.page().steps("id", &edits);
            assert_eq!(result.is_ok(), (1..=4).contains(&index));
            if let Ok((steps, slots)) = result {
                let info = slots.game_layout.unwrap();
                assert_eq!(info["starter_platform"], index);
                let boots = steps[3].arguments["commands"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|c| c["fill"] == "#DB6C37")
                    .map(|c| c["y"].as_f64().unwrap() + c["height"].as_f64().unwrap())
                    .reduce(f64::max)
                    .unwrap();
                assert_eq!(
                    boots,
                    info["landings"][index as usize - 1][1].as_f64().unwrap()
                );
            }
        }
        let defaults = Starter::Game
            .page()
            .instructions(true, &Overrides::default())
            .unwrap();
        assert_eq!(defaults["game_layout"]["starter_platform"], 1);
    }

    #[test]
    fn platforms_and_sprite_envelopes_stay_disjoint() {
        for (w, h) in (320..=800)
            .flat_map(|n| [(320, n), (n, 320)])
            .chain([(3840, 2160), (4320, 7680)])
        {
            let stage = Stage::new(w as f64, h as f64);
            let half = stage.span / 2.;
            let p = stage.pixel;
            assert!(half > 8. * p);
            for (i, &[x, y]) in stage.landings.iter().enumerate() {
                assert!(x - half > 0. && x + half < stage.w);
                assert!(y > 16. * p && y + 7. * p < stage.h);
                for &[next, upper] in &stage.landings[i + 1..] {
                    assert!(upper < y);
                    assert!((next - x).abs() > stage.span + 1. || y - upper > 23. * p + 1.);
                }
            }
        }
    }
}
