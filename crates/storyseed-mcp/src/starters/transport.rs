//! The van uses one physical scale. The skyline, lake and highway span the page.
use super::{responsive::Placement, Anchor, Overrides, Page, Slots, Step, Tool};
use anyhow::{Context, Result};
use serde_json::{json, Value};

struct Landscape {
    width: f64,
    height: f64,
    scale: f64,
    horizon: f64,
    road: f64,
    ground: f64,
}

impl Landscape {
    fn new(page: &Page) -> Self {
        let (width, height) = (page.width as f64, page.height as f64);
        let scale = (width / 880.).min(height / 600.);
        let ground = (height * 0.875).round();
        Self {
            width,
            height,
            scale,
            ground,
            road: (ground - 59. * scale).round(),
            horizon: (height * 0.56).round(),
        }
    }

    fn sky(&self, out: &mut Vec<Value>) {
        let (w, h) = (self.width, self.height);
        let radius = (h * 0.157).min(w * 0.17);
        out.push(
            json!({"type":"ellipse","cx":w*0.737,"cy":h*0.235,"rx":radius,"ry":radius,
            "fill":"#FFEBA6","color_slot":"sun"}),
        );
        for (x, y, factor) in [(0.057, 0.115, 1.), (0.365, 0.083, 0.7), (0.80, 0.27, 0.86)] {
            let k = radius * factor / 95.;
            let (x, y) = (x * w, y * h);
            out.push(
                json!({"type":"rect","x":x,"y":y,"width":108.*k,"height":12.*k,
                "radius":6.*k,"fill":"#FFF4D9"}),
            );
            for (dx, r) in [(31., 14.), (58., 21.)] {
                out.push(
                    json!({"type":"ellipse","cx":x+dx*k,"cy":y,"rx":r*k,"ry":r*k,"fill":"#FFF4D9"}),
                );
            }
        }
        // Shared vertices keep the snow and the shaded face on the same ridgeline.
        let y = self.horizon;
        let peak = [0.274 * w, (0.35 * y).max(y - w * 0.78)];
        let foot = [0., 0.93 * y];
        let pass = [0.49 * w, 0.81 * y];
        let along = |to: [f64; 2], t: f64| {
            [
                peak[0] + (to[0] - peak[0]) * t,
                peak[1] + (to[1] - peak[1]) * t,
            ]
        };
        out.push(
            json!({"type":"smooth_fill","color":"#558FA5","color_slot":"ridge",
            "vertices":[foot,peak,pass,[w*0.60,y*0.64],[w*0.72,y*0.83],[w*0.90,y*0.52],
                [w,y*0.72],[w,y],[0,y]]}),
        );
        out.push(
            json!({"type":"smooth_fill","color":"#427B92","color_slot":"shade",
            "vertices":[peak,[0.31*w,y*0.63],[0.268*w,y*0.85],[0.42*w,y],pass]}),
        );
        out.push(
            json!({"type":"smooth_fill","color":"#FFF4D9","vertices":[along(foot,0.47),peak,
            along(pass,0.52),[w*0.308,along(pass,0.30)[1]],[w*0.284,along(pass,0.45)[1]],
            [w*0.241,along(foot,0.23)[1]]]}),
        );
        out.push(
            json!({"type":"smooth_fill","color":"#326881","color_slot":"hills",
            "vertices":[[0,0.69*y],[0.135*w,0.78*y],[0.31*w,0.95*y],[0.5*w,0.735*y],
                [0.71*w,0.94*y],[w,0.68*y],[w,y],[0,y]]}),
        );
    }

    fn foreground(&self, out: &mut Vec<Value>) {
        let (w, h, s) = (self.width, self.height, self.scale);
        let bank = (self.road - 28. * s).round();
        // Overlap adjacent bands below their visible edges to avoid seams.
        for (y, color, slot) in [
            (self.horizon, "#35868D", "lake"),
            (bank, "#EAB060", "bank"),
            (self.road, "#506270", "road"),
        ] {
            out.push(json!({"type":"rect","x":0,"y":y,"width":w,"height":h-y,"fill":color,"color_slot":slot}));
        }
        let water = bank - self.horizon;
        for (x, t, len) in [
            (0.02, 0.2, 0.14),
            (0.19, 0.36, 0.07),
            (0.05, 0.63, 0.13),
            (0.38, 0.14, 0.23),
            (0.33, 0.53, 0.14),
            (0.61, 0.11, 0.23),
            (0.68, 0.22, 0.14),
            (0.64, 0.34, 0.18),
            (0.72, 0.51, 0.08),
            (0.87, 0.29, 0.12),
            (0.88, 0.75, 0.09),
        ] {
            out.push(
                json!({"type":"rect","x":x*w,"y":self.horizon+t*water,"width":len*w,
                "height":3.*s,"fill":"#A4E2D4","color_slot":"ripples"}),
            );
        }
        // A distant boat fits only when the roof rack leaves water visible.
        let roof = self.ground - 329. * s;
        if roof - self.horizon >= 0.12 * w {
            let x = 0.315 * w;
            let y = self.horizon + 0.087 * w;
            let r = 0.033 * w;
            out.push(json!({"type":"smooth_fill","color":"#FFF4D9","vertices":[
                [x,y-2.3*r],[x,y-0.18*r],[x-0.91*r,y-0.18*r]]}));
            out.push(json!({"type":"smooth_fill","color":"#FFEBA6","vertices":[
                [x+0.1*r,y-1.76*r],[x+r,y-0.18*r],[x+0.1*r,y-0.18*r]]}));
            out.push(json!({"type":"smooth_fill","color":"#172D3B","vertices":[
                [x-1.2*r,y],[x+1.25*r,y],[x+0.83*r,y+0.27*r],[x-0.85*r,y+0.27*r]]}));
        }
        // Trees grow from the bank, behind the van, regardless of its anchor.
        for (x, factor) in [
            (0.035, 0.76),
            (0.10, 1.18),
            (0.161, 0.54),
            (0.875, 0.69),
            (0.949, 1.),
        ] {
            let cx = w * x;
            let base = bank + 13. * s;
            let size = factor * (h * 0.245).min(w * 0.27);
            for layer in 0..3 {
                let t = layer as f64;
                let bottom = base - size * (0.43 - 0.215 * t);
                let r = size * (0.132 + 0.043 * t);
                out.push(json!({"type":"smooth_fill","vertices":[[cx,bottom-size*0.57],
                    [(cx-r).max(0.),bottom],[(cx+r).min(w),bottom]],"color":"#172D3B","color_slot":"trees"}));
            }
        }
        let count = (w / (225. * s)).round();
        let pitch = w / count;
        for i in 0..count as usize {
            out.push(
                json!({"type":"rect","x":(i as f64+0.16)*pitch,"y":(self.ground+h)/2.,
                "width":pitch*0.68,"height":9.*s,"fill":"#FFF4D9","color_slot":"markings"}),
            );
        }
    }
}

pub(super) fn recipe(
    page: &Page,
    mut steps: Vec<Step>,
    edits: &Overrides,
) -> Result<(Vec<Step>, Slots)> {
    let scene = Landscape::new(page);
    let (w, s) = (scene.width, scene.scale);
    let anchor = edits.starter_anchor.unwrap_or_default();
    // The shadow extends 374 units either side of x=476. Keep it on the road.
    let travel = (w / 2. - 390. * s).min(w * 0.22);
    let cx = w / 2.
        + match anchor {
            Anchor::Left => -travel,
            Anchor::Center => 0.,
            Anchor::Right => travel,
        };
    let frame = Placement::pin((476., 525.), (cx, scene.ground), s);
    let args = &mut steps[0].arguments;
    for cmd in args["commands"].as_array_mut().context("van commands")? {
        frame.apply(cmd)?;
    }
    let mut background = Vec::new();
    scene.sky(&mut background);
    scene.foreground(&mut background);
    let arguments = json!({"composition_id":args["composition_id"],"commands":background});
    steps.insert(
        0,
        Step {
            tool: Tool::Draw,
            arguments,
        },
    );
    let mut slots = edits.apply(&mut steps, page)?;
    slots.transport_layout = Some(json!({"anchor":anchor,"choices":["left","center","right"],
        "vehicle":[cx-333.*s,scene.ground-329.*s,666.*s,329.*s],
        "road_top":scene.road,"ground_y":scene.ground}));
    Ok((steps, slots))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::starters::Starter;

    #[test]
    fn anchoring_preserves_wheelbase_and_contact_patch() {
        for (w, h) in [
            (320, 800),
            (800, 320),
            (880, 600),
            (960, 600),
            (721, 721),
            (4320, 7680),
            (7680, 4320),
        ] {
            let mut page = Starter::Transport.page();
            (page.width, page.height) = (w, h);
            let mut previous = 0.;
            for anchor in [Anchor::Left, Anchor::Center, Anchor::Right] {
                let edits = Overrides {
                    starter_anchor: Some(anchor),
                    ..Default::default()
                };
                let (steps, slots) = page.steps("test", &edits).unwrap();
                let layout = slots.transport_layout.unwrap();
                let ground = layout["ground_y"].as_f64().unwrap();
                let scale = layout["vehicle"][2].as_f64().unwrap() / 666.;
                let commands = steps[1].arguments["commands"].as_array().unwrap();
                let shadow = &commands[0];
                let cx = shadow["cx"].as_f64().unwrap();
                let rx = shadow["rx"].as_f64().unwrap();
                assert!(cx > previous && cx > rx && cx + rx < w as f64);
                previous = cx;
                let mut axles = vec![];
                for c in commands.iter().filter(|c| c["type"] == "ellipse") {
                    let bottom = c["cy"].as_f64().unwrap() + c["ry"].as_f64().unwrap();
                    assert!(bottom <= ground + 1e-6);
                    if (bottom - ground).abs() < 1e-6 && c["rx"] == c["ry"] {
                        assert!((c["rx"].as_f64().unwrap() - 61. * scale).abs() < 1e-6);
                        axles.push(c["cx"].as_f64().unwrap());
                    }
                }
                assert_eq!(axles.len(), 2);
                assert!((axles[1] - axles[0] - 377. * scale).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn sailboat_fits_in_visible_water_or_is_omitted() {
        for (height, visible) in [(626, false), (630, true), (1000, true)] {
            let mut page = Starter::Transport.page();
            (page.width, page.height) = (400, height);
            let scene = Landscape::new(&page);
            let mut commands = vec![];
            scene.foreground(&mut commands);
            let boat: Vec<_> = commands
                .iter()
                .filter(|c| c["type"] == "smooth_fill" && c.get("color_slot").is_none())
                .collect();
            assert_eq!(boat.len(), if visible { 3 } else { 0 });
            for c in boat {
                for p in c["vertices"].as_array().unwrap() {
                    let y = p[1].as_f64().unwrap();
                    assert!(y > scene.horizon && y < scene.ground - 329. * scene.scale);
                }
            }
        }
    }
}
