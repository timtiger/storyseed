//! Recompose the shorelines around a shared horizon. The disk and boat stay rigid.
use super::{responsive::Placement, Anchor, Overrides, Page, Slots, Step, Tool};
use anyhow::{ensure, Result};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
struct Art {
    ridges: [Vec<[f64; 2]>; 3],
    boat: Vec<Value>,
}

struct Lake {
    w: f64,
    h: f64,
    horizon: f64,
    sun: [f64; 3],
}

impl Lake {
    fn sky(&self) -> Vec<Value> {
        let [x, y, r] = self.sun;
        let mut out = vec![];
        for (radius, fill, slot) in [(1.24 * r, "#FFB876", "glow"), (r, "#FFF1B9", "sun")] {
            out.push(
                json!({"type":"ellipse","cx":x,"cy":y,"rx":radius,"ry":radius,
                "fill":fill,"color_slot":slot}),
            );
        }
        for (cx, cy, rx) in [
            (0.16, 0.31, 0.15),
            (0.27, 0.35, 0.09),
            (0.88, 0.40, 0.11),
            (0.82, 0.44, 0.06),
        ] {
            out.push(json!({"type":"ellipse","cx":cx*self.w,"cy":cy*self.horizon,
                "rx":rx*self.w,"ry":rx*r*0.37,"fill":"#FFDAA8","color_slot":"cloud"}));
        }
        for (cx, cy, k) in [
            (0.425, 0.26, 0.21),
            (0.473, 0.325, 0.155),
            (0.392, 0.36, 0.115),
        ] {
            let (bx, by, d) = (cx * self.w, cy * self.horizon, k * r);
            out.push(json!({"type":"smooth_fill","vertices":[[bx-d,by-d*0.27],[bx-d*0.4,by-d*0.23],
                [bx,by],[bx+d*0.44,by-d*0.4],[bx+d,by-d*0.48],[bx+d*0.45,by-d*0.19],[bx,by+d*0.28],[bx-d*0.46,by-d*0.06]],
                "color":"#623953","color_slot":"birds"}));
        }
        out
    }

    fn mountains(&self, ridges: [Vec<[f64; 2]>; 3]) -> Vec<Value> {
        let relief = (self.horizon * 0.52).min(self.w * 0.46);
        let colors = [
            ("ridge", "#D97864"),
            ("hills", "#A15057"),
            ("foothills", "#623953"),
        ];
        ridges
            .into_iter()
            .zip(colors)
            .map(|(mut points, (slot, color))| {
                for [x, y] in &mut points {
                    *x *= self.w / 100.;
                    *y = self.horizon - *y * relief / 100.;
                }
                let n = points.len();
                points.extend([[self.w, self.horizon + 2.], [0., self.horizon + 2.]]);
                json!({"brush":"fill","curve":"natural","points":points,"corners":[1,n,n+1,n+2],
                "color":color,"color_slot":slot})
            })
            .collect()
    }

    fn water(&self) -> Vec<Value> {
        let (w, y, d) = (self.w, self.horizon, self.h - self.horizon);
        let mut out = vec![json!({"type":"rect","x":0,"y":y,"width":w,"height":d,
            "fill":"#42818A","color_slot":"lake"})];
        // Broken streaks broaden toward the viewer, centered under the sun.
        let [sx, _, r] = self.sun;
        for i in 0..18 {
            let t = i as f64 / 18.;
            let offset = ((i * 7 + i * i) % 17) as f64 / 11. - 0.65;
            out.push(json!({"type":"ellipse","cx":sx+offset*r*(0.5+t),
                "cy":y+d*(0.02+0.36*t+0.48*t*t),"rx":r*(0.94-0.51*t-offset.abs()*0.52),
                "ry":d.min(w*0.62)*(0.005+t*0.006),"fill":"#FFDA8E","color_slot":"light"}));
        }
        for (x, v, length) in [
            (0.25, 0.10, 0.12),
            (0.32, 0.14, 0.07),
            (0.83, 0.16, 0.09),
            (0.15, 0.28, 0.08),
            (0.81, 0.33, 0.05),
            (0.18, 0.54, 0.047),
            (0.38, 0.78, 0.06),
            (0.28, 0.72, 0.085),
            (0.54, 0.89, 0.09),
            (0.47, 0.94, 0.04),
        ] {
            out.push(json!({"type":"ellipse","cx":w*x,"cy":y+d*v,"rx":length*w,
                "ry":d.min(w*0.62)*0.008,"fill":"#74ACAA","color_slot":"waves"}));
        }
        // Frame the open water. Keep both banks outside the boat's travel.
        for (side, level) in [(0., 0.47), (1., 0.30)] {
            let x = |t: f64| w * (side + (1. - 2. * side) * t);
            let bottom = |t: f64| y + d * (level + t);
            let bank = json!([
                [x(0.), bottom(0.)],
                [x(0.11), bottom(0.06)],
                [x(0.18), bottom(0.20)],
                [x(0.197), bottom(0.215)],
                [x(0.21), bottom(0.24)],
                [x(0.115), bottom(0.265)],
                [x(0.053), bottom(0.32)],
                [x(0.12), bottom(0.36)],
                [x(0.18), bottom(0.37)],
                [x(0.20), bottom(0.40)],
                [x(0.09), bottom(0.43)],
                [x(0.16), y + d * 0.94],
                [x(0.255), y + d * 0.955],
                [x(0.30 + 0.09 * side), self.h],
                [x(0.), self.h]
            ]);
            out.push(json!({"type":"smooth_fill","vertices":bank,"color":"#172C40","color_slot":"shore"}));
            for (i, (t, height)) in [(0.054, 0.36), (0.092, 0.23), (0.132, 0.16), (0.165, 0.10)]
                .into_iter()
                .enumerate()
            {
                let cx = x(t);
                let base = bottom(0.08 + 0.046 * i as f64);
                let size = height * w.min(self.h) * (1. + side * 0.2);
                let mut vertices = vec![[cx, base - size]];
                for sign in [1., -1.] {
                    for j in 0..10 {
                        let k = if sign > 0. { j } else { 9 - j };
                        let tier = (k / 2) as f64;
                        let edge = k % 2 == 0;
                        let dx = (0.065 + tier * 0.024) * if edge { 1. } else { 0.42 };
                        let dy = 0.30 + tier * 0.162 - if edge { 0. } else { 0.055 };
                        vertices.push([
                            (cx + sign * dx * size).clamp(0., w),
                            base - size * (1. - dy),
                        ]);
                    }
                    if sign > 0. {
                        vertices.extend([[cx + size * 0.019, base], [cx - size * 0.019, base]]);
                    }
                }
                out.push(json!({"type":"smooth_fill","vertices":vertices,"color":"#172C40","color_slot":"shore"}));
            }
        }
        out
    }
}

pub(super) fn recipe(page: &Page, id: &str, edits: &Overrides) -> Result<(Vec<Step>, Slots)> {
    let Art { ridges, mut boat } = serde_json::from_str(page.source)?;
    let (w, h) = (page.width as f64, page.height as f64);
    let auto = (45. + 10. * w / h).clamp(51., 58.).round() as u8;
    let pct = edits.starter_horizon.unwrap_or(auto);
    ensure!((35..=70).contains(&pct), "starter_horizon must be 35 to 70");
    let horizon = (h * f64::from(pct) / 100.).round();
    let radius = (0.13 * w).min(0.205 * horizon);
    let scene = Lake {
        w,
        h,
        horizon,
        sun: [0.65 * w, 0.60 * horizon, radius],
    };
    let anchor = edits.starter_anchor.unwrap_or_default();
    let cx = w * match anchor {
        Anchor::Left => 0.32,
        Anchor::Center => 0.5,
        Anchor::Right => 0.68,
    };
    let depth = h - horizon;
    // Reserve the central 56% of the lake for the hull, mast and reflection.
    let base = horizon + depth * 0.53;
    let scale = (w / 610.).min(h / 430.).min(depth / 248.);
    // Reflections share the boat's coordinate system and move with it.
    for (x, y, half) in [
        (54, 116, 44),
        (49, 121, 28),
        (60, 126, 24),
        (48, 134, 14),
        (54, 144, 9),
    ] {
        boat.push(
            json!({"brush":"pen","points":[[x-half,y],[x+half,y]],"width":2.6,
            "color":"#25455B","color_slot":"shadow"}),
        );
    }
    let frame = Placement::pin((54., 114.), (cx, base), scale);
    for stroke in &mut boat {
        frame.apply(stroke)?;
    }
    let draw = |commands: Vec<Value>| Step {
        tool: Tool::Draw,
        arguments: json!({"composition_id":id,"commands":commands}),
    };
    let curves = |strokes: Vec<Value>| Step {
        tool: Tool::DrawCurves,
        arguments: json!({"composition_id":id,"units":"px","antialias":true,"strokes":strokes}),
    };
    let mut steps = vec![
        draw(scene.sky()),
        curves(scene.mountains(ridges)),
        draw(scene.water()),
        curves(boat),
    ];
    let mut slots = edits.apply(&mut steps, page)?;
    slots.landscape_layout = Some(json!({"anchor":anchor,"choices":["left","center","right"],
        "starter_horizon":pct,"horizon_y":horizon,"sun":scene.sun,
        "boat":[cx-56.*scale,base-116.*scale,112.*scale,154.*scale]}));
    Ok((steps, slots))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::starters::Starter;

    #[test]
    fn horizon_only_applies_to_lakes_and_must_be_in_range() {
        for (starter, pct) in [
            (Starter::Landscape, 34),
            (Starter::Landscape, 71),
            (Starter::Transport, 55),
        ] {
            let edits = Overrides {
                starter_horizon: Some(pct),
                ..Default::default()
            };
            assert!(!edits.is_empty());
            assert!(starter.page().steps("lake", &edits).is_err());
        }
    }

    #[test]
    fn sails_stay_proportional_and_reflections_clear_the_shore() {
        let mut page = Starter::Landscape.page();
        for (w, h, auto) in [
            (320, 800, 51),
            (800, 320, 58),
            (721, 721, 55),
            (7680, 4320, 58),
            (4320, 7680, 51),
        ] {
            (page.width, page.height) = (w, h);
            for pct in [None, Some(35), Some(70)] {
                let mut last = 0.;
                for anchor in [Anchor::Left, Anchor::Center, Anchor::Right] {
                    let edits = Overrides {
                        starter_anchor: Some(anchor),
                        starter_horizon: pct,
                        ..Default::default()
                    };
                    let (steps, slots) = page.steps("lake", &edits).unwrap();
                    let frame = slots.landscape_layout.unwrap();
                    assert_eq!(frame["starter_horizon"], pct.unwrap_or(auto));
                    let [x, y, bw, bh]: [f64; 4] =
                        serde_json::from_value(frame["boat"].clone()).unwrap();
                    assert!(x > last && x > 0.22 * w as f64 && x + bw < 0.78 * w as f64);
                    assert!(y > frame["horizon_y"].as_f64().unwrap() && y + bh < h as f64);
                    last = x;
                    let strokes = steps.last().unwrap().arguments["strokes"]
                        .as_array()
                        .unwrap();
                    let mut points = Vec::new();
                    for stroke in strokes {
                        let path: Vec<[f64; 2]> =
                            serde_json::from_value(stroke["points"].clone()).unwrap();
                        assert!(path
                            .iter()
                            .all(|&[u, v]| u >= x && u <= x + bw && v >= y && v <= y + bh));
                        points.extend(path);
                    }
                    let extent = |i: usize| {
                        points.iter().map(|p| p[i]).fold(f64::MIN, f64::max)
                            - points.iter().map(|p| p[i]).fold(f64::MAX, f64::min)
                    };
                    // Design bounds include the pennant and the last reflected streak.
                    assert!((extent(0) / extent(1) - 99. / 142.).abs() < 1e-8);
                }
            }
        }
    }
}
