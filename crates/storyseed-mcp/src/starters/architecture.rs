//! Assemble the cabin upward from a fixed doorstep. One scale for all storeys.
use super::{responsive::Placement, Anchor, Overrides, Page, Slots, Step, Tool};
use anyhow::{ensure, Result};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
struct Cabin {
    storey: Vec<Value>,
    entrance: Vec<Value>,
    window: Vec<Value>,
    gable: Vec<Value>,
}

const WIDTH: f64 = 320.;
const FLOOR: f64 = 108.;
const ROOF: f64 = 120.;

struct View {
    w: f64,
    h: f64,
    ground: f64,
    cx: f64,
    scale: f64,
    floors: u8,
}

impl View {
    fn new(page: &Page, anchor: Anchor, floors: u8) -> Self {
        let (w, h) = (page.width as f64, page.height as f64);
        let scale = (w * 0.63 / WIDTH).min(h * 0.52 / (ROOF + FLOOR * f64::from(floors)));
        // Leave room for the tallest firs even on very narrow canvases.
        let travel = (w * 0.365 - WIDTH * scale / 2.).min(0.20 * w);
        let cx = w / 2.
            + match anchor {
                Anchor::Left => -travel,
                Anchor::Center => 0.,
                Anchor::Right => travel,
            };
        Self {
            w,
            h,
            cx,
            scale,
            floors,
            ground: (h * 0.765).round(),
        }
    }

    fn distance(&self) -> Vec<Value> {
        let (w, h) = (self.w, self.h);
        let r = w.min(h) * 0.089;
        let mut out = vec![
            json!({"type":"ellipse","cx":w*0.795,"cy":h*0.162,"rx":r,"ry":r,
            "fill":"#FFFADE","color_slot":"sun"}),
        ];
        for (x, y, l) in [
            (0.19, 0.16, 0.13),
            (0.29, 0.19, 0.083),
            (0.63, 0.215, 0.055),
            (0.94, 0.125, 0.045),
        ] {
            out.push(json!({"type":"ellipse","cx":w*x,"cy":h*y,"rx":l*w,"ry":0.075*r,"fill":"#FFF2D9","color_slot":"cloud"}));
        }
        let base = h * 0.68;
        let relief = (0.42 * h).min(0.78 * w);
        // Snow caps and rock share the two slope segments at each summit.
        for (x, height, span) in [(0.55, 0.62, 0.46), (0.79, 0.86, 0.42), (0.21, 1., 0.52)] {
            let peak = [w * x, base - relief * height];
            let left = [(w * (x - span)).max(0.), base];
            let right = [(w * (x + span)).min(w), base];
            let along = |p: [f64; 2], t: f64| {
                [
                    peak[0] + (p[0] - peak[0]) * t,
                    peak[1] + (p[1] - peak[1]) * t,
                ]
            };
            out.push(json!({"type":"smooth_fill","vertices":[left,peak,right],"color":"#B38480","color_slot":"peaks"}));
            out.push(json!({"type":"smooth_fill","vertices":[peak,right,[peak[0]-0.046*w,base],[peak[0]+0.035*w,base-0.53*height*relief]],"color":"#966876","color_slot":"rock"}));
            out.push(json!({"type":"smooth_fill","vertices":[along(left,0.31),peak,along(right,0.30),
                [peak[0]+0.035*w,peak[1]+0.19*height*relief],[peak[0],peak[1]+0.285*height*relief],
                [peak[0]-w*0.022,peak[1]+0.195*height*relief]],"color":"#FFF7E4","color_slot":"snow"}));
        }
        out.push(json!({"type":"smooth_fill","vertices":[[0,h*0.46],[0.25*w,h*0.57],[0.4*w,h*0.59],
            [0.55*w,h*0.50],[0.82*w,h*0.55],[w,h*0.43],[w,base],[0,base]],"color":"#526471","color_slot":"hills"}));
        out
    }

    fn foreground(&self) -> Vec<Value> {
        let (w, h, s) = (self.w, self.h, self.scale);
        let mut out = vec![
            json!({"type":"rect","x":0,"y":0.66*h,"width":w,"height":0.34*h,
            "fill":"#FFF7E4","color_slot":"snow"}),
        ];
        for (x, y, length) in [
            (0.17, 0.735, 0.11),
            (0.84, 0.725, 0.085),
            (0.76, 0.86, 0.12),
            (0.87, 0.89, 0.066),
            (0.15, 0.935, 0.093),
        ] {
            out.push(
                json!({"type":"ellipse","cx":x*w,"cy":y*h,"rx":w*length,"ry":0.006*h,
                "fill":"#B5B5BB","color_slot":"shadow"}),
            );
        }
        for (x, y, height) in [
            (0.195, 0.69, 0.22),
            (0.86, 0.70, 0.26),
            (0.91, 0.707, 0.35),
            (0.126, 0.714, 0.27),
            (0.068, 0.78, 0.43),
            (0.932, 0.79, 0.49),
        ] {
            let (cx, base, size) = (w * x, h * y, (w.min(h) * height).min(w * 0.39));
            let (slot, color) = if y > 0.75 {
                ("pine", "#173E48")
            } else {
                ("forest", "#2A5960")
            };
            out.push(json!({"type":"ellipse","cx":cx,"cy":base,"rx":size*0.17,"ry":size*0.022,"fill":"#B5B5BB","color_slot":"shadow"}));
            out.push(json!({"type":"rect","x":cx-size*0.021,"y":base-size*0.26,"width":size*0.042,"height":size*0.26,"fill":color,"color_slot":slot}));
            for tier in 0..4 {
                let k = f64::from(tier);
                let half = (0.083 + 0.028 * k) * size;
                let top = base - (1. - 0.174 * k) * size;
                let bottom = top + 0.36 * size;
                out.push(
                    json!({"type":"smooth_fill","vertices":[[cx,top],[cx+half,bottom],
                    [cx,bottom-0.039*size],[cx-half,bottom]],"color":color,"color_slot":slot}),
                );
                if tier == 0 {
                    out.push(json!({"type":"smooth_fill","vertices":[[cx,top],[cx+half*0.61,top+size*0.22],
                        [cx,top+size*0.17],[cx-half*0.61,top+size*0.22]],"color":"#FFF7E4","color_slot":"snow"}));
                }
            }
        }
        // Widen the path toward the viewer, starting exactly at the threshold.
        out.push(json!({"type":"ellipse","cx":self.cx,"cy":self.ground,"rx":171.*s,"ry":9.*s,"fill":"#B5B5BB","color_slot":"shadow"}));
        let mut path = Vec::new();
        for i in 0..=32 {
            let t = i as f64 / 32.;
            let center = self.cx
                + (w * 0.55 - self.cx) * t * t * (3. - 2. * t)
                + 0.12 * w.min(h) * (t * std::f64::consts::TAU).sin();
            let half = 34. * s * (1. - t) + w * 0.165 * t;
            let y = self.ground + (h - self.ground) * t;
            path.push([center - half, y]);
            path.insert(0, [center + half, y]);
        }
        out.push(
            json!({"type":"smooth_fill","vertices":path,"color":"#EAB888","color_slot":"path"}),
        );
        out
    }

    fn house(&self, art: &Cabin) -> Result<Vec<Value>> {
        let mut out = Vec::new();
        let s = self.scale;
        let mut place = |parts: &[Value], x: f64, y: f64| -> Result<()> {
            let frame = Placement::pin((0., 0.), (x, y), s);
            for mut cmd in parts.iter().cloned() {
                frame.apply(&mut cmd)?;
                out.push(cmd);
            }
            Ok(())
        };
        let left = self.cx - WIDTH * s / 2.;
        for floor in 0..self.floors {
            let y = self.ground - f64::from(floor + 1) * FLOOR * s;
            place(&art.storey, left, y)?;
            for dx in [-88., 88.] {
                place(&art.window, self.cx + dx * s, y)?;
            }
            if floor == 0 {
                place(&art.entrance, left, y)?;
            } else {
                place(&art.window, self.cx, y)?;
            }
        }
        place(&art.gable, left, self.ground - self.height())?;
        Ok(out)
    }

    fn height(&self) -> f64 {
        (ROOF + FLOOR * f64::from(self.floors)) * self.scale
    }
}

pub(super) fn recipe(page: &Page, id: &str, edits: &Overrides) -> Result<(Vec<Step>, Slots)> {
    let floors = edits.starter_floors.unwrap_or(1);
    ensure!(
        (1..=3).contains(&floors),
        "starter_floors must be 1, 2 or 3"
    );
    let anchor = edits.starter_anchor.unwrap_or_default();
    let view = View::new(page, anchor, floors);
    let art: Cabin = serde_json::from_str(page.source)?;
    let mut steps: Vec<_> = [view.distance(), view.foreground(), view.house(&art)?]
        .into_iter()
        .map(|commands| Step {
            tool: Tool::Draw,
            arguments: json!({"composition_id":id,"commands":commands}),
        })
        .collect();
    let mut slots = edits.apply(&mut steps, page)?;
    let width = WIDTH * view.scale;
    slots.architecture_layout = Some(
        json!({"starter_floors":floors,"anchor":anchor,"choices":["left","center","right"],
        "cabin":[view.cx-width/2.,view.ground-view.height(),width,view.height()],
        "doorstep":[view.cx,view.ground],"floor_height":FLOOR*view.scale}),
    );
    Ok((steps, slots))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::starters::Starter;

    #[test]
    fn floors_are_specific_to_the_cabin() {
        for (starter, floors) in [
            (Starter::Architecture, 0),
            (Starter::Architecture, 4),
            (Starter::Landscape, 2),
        ] {
            let edits = Overrides {
                starter_floors: Some(floors),
                ..Default::default()
            };
            assert!(!edits.is_empty());
            assert!(starter.page().steps("cabin", &edits).is_err());
        }
        let info = Starter::Architecture
            .page()
            .instructions(true, &Overrides::default())
            .unwrap();
        assert_eq!(info["architecture_layout"]["starter_floors"], 1);
        assert_eq!(info["architecture_layout"]["anchor"], "center");
    }

    #[test]
    fn storeys_meet_the_gable_and_threshold_at_every_anchor() -> Result<()> {
        let mut page = Starter::Architecture.page();
        for (w, h) in [
            (320, 800),
            (800, 320),
            (721, 721),
            (840, 480),
            (4320, 7680),
            (7680, 4320),
        ] {
            (page.width, page.height) = (w, h);
            for floors in 1..=3 {
                let mut last = 0.;
                for anchor in [Anchor::Left, Anchor::Center, Anchor::Right] {
                    let edits = Overrides {
                        starter_floors: Some(floors),
                        starter_anchor: Some(anchor),
                        ..Default::default()
                    };
                    let (steps, slots) = page.steps("cabin", &edits)?;
                    let frame = slots.architecture_layout.unwrap();
                    let [x, y, width, height]: [f64; 4] =
                        serde_json::from_value(frame["cabin"].clone())?;
                    let [cx, ground]: [f64; 2] = serde_json::from_value(frame["doorstep"].clone())?;
                    let s = width / WIDTH;
                    assert!(
                        last < cx && x > 0. && x + width < w as f64 && y > 0. && ground < h as f64
                    );
                    last = cx;
                    let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-6, "{a} != {b}");
                    close(x + width / 2., cx);
                    close(y + height, ground);
                    let house = steps[2].arguments["commands"].as_array().unwrap();
                    let walls: Vec<_> = house
                        .iter()
                        .filter(|c| c["fill"] == slots.starter_colors["timber"])
                        .collect();
                    assert_eq!(walls.len(), floors as usize);
                    let mut seam = ground;
                    for wall in walls {
                        let top = wall["y"].as_f64().unwrap();
                        close(top + wall["height"].as_f64().unwrap(), seam);
                        close(wall["width"].as_f64().unwrap(), 268. * s);
                        seam = top;
                    }
                    close(seam, y + ROOF * s);
                    let roof = house
                        .iter()
                        .find(|c| c["color"] == slots.starter_colors["roof"])
                        .unwrap();
                    let edge = &roof["vertices"];
                    close(edge[0][0].as_f64().unwrap(), x);
                    close(edge[1][0].as_f64().unwrap(), cx);
                    close(edge[1][1].as_f64().unwrap(), y);
                    close(edge[2][0].as_f64().unwrap(), x + width);
                    let door = house
                        .iter()
                        .find(|c| c["fill"] == slots.starter_colors["door"])
                        .unwrap();
                    close(
                        door["x"].as_f64().unwrap() + door["width"].as_f64().unwrap() / 2.,
                        cx,
                    );
                    close(
                        door["y"].as_f64().unwrap() + door["height"].as_f64().unwrap(),
                        ground - 4. * s,
                    );
                }
            }
        }
        Ok(())
    }
}
