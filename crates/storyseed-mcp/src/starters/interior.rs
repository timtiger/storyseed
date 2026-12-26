//! A front-facing room. Pin furniture to the floor and rebuild the view inside the window.
use super::{responsive::Placement, Overrides, Page, Slots, Step, Tool};
use anyhow::Result;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
struct Furniture {
    print: Vec<Value>,
    lamp: Vec<Value>,
    rug: Vec<Value>,
    sofa: Vec<Value>,
    tail: Vec<Value>,
    stems: Vec<Value>,
    leaves: Vec<Value>,
    pot: Vec<Value>,
    end_table: Vec<Value>,
    coffee: Vec<Value>,
}

struct Room {
    w: f64,
    h: f64,
    scale: f64,
    side: f64,
    ground: f64,
    floor: f64,
    stacked: bool,
    window: [f64; 4],
}

impl Room {
    fn new(w: f64, h: f64) -> Self {
        let scale = (w / 800.).min(h / 640.);
        let ground = h - 102. * scale - (h - 640. * scale) * 0.07;
        let stacked = w < 1.25 * h;
        let top = 0.068 * h;
        let width = w * if stacked { 0.62 } else { 0.505 };
        Self {
            w,
            h,
            scale,
            ground,
            stacked,
            side: w / 2. - 255. * scale,
            floor: (ground - 61. * scale).round(),
            window: [w * 0.055, top, width, ground - 172. * scale - top],
        }
    }

    fn view(&self, out: &mut Vec<Value>) {
        let [x, y, w, h] = self.window;
        let s = self.scale;
        let rim = 10. * s;
        out.push(
            json!({"type":"rect","x":x-rim,"y":y-rim,"width":w+2.*rim,"height":h+rim,
            "fill":"#80412C","color_slot":"wood"}),
        );
        out.push(json!({"type":"rect","x":x,"y":y,"width":w,"height":h,"fill":"#9ED9D3","color_slot":"sky"}));
        let r = (0.12 * w).min(0.145 * h);
        let sx = x + w * 0.824;
        out.push(
            json!({"type":"ellipse","cx":sx,"cy":y+h*0.265,"rx":r,"ry":r,
            "fill":"#FFECC2","color_slot":"sun"}),
        );
        for (px, py, len) in [
            (0.05, 0.23, 0.2),
            (0.19, 0.19, 0.15),
            (0.41, 0.34, 0.18),
            (0.61, 0.12, 0.12),
        ] {
            out.push(json!({"type":"rect","x":x+w*px,"y":y+h*py,"width":w*len,
                "height":6.*s,"radius":3.*s,"fill":"#FFF4D9"}));
        }
        // Limit relief in tall windows so that the mountain slopes don't turn into spikes.
        let lake = y + 0.775 * h;
        let relief = h.min(w * 1.45);
        let ridge = |t: f64| lake - relief * t;
        out.push(
            json!({"type":"smooth_fill","vertices":[[x,lake],[x,ridge(0.155)],[x+0.2*w,ridge(0.45)],
            [x+0.43*w,ridge(0.165)],[x+0.58*w,ridge(0.305)],[x+0.78*w,ridge(0.125)],
            [x+w,ridge(0.265)],[x+w,lake]],"color":"#69A89D","color_slot":"peaks"}),
        );
        out.push(
            json!({"type":"smooth_fill","vertices":[[x,lake],[x,ridge(0.115)],[x+0.24*w,ridge(0.205)],
            [x+0.56*w,lake],[x+0.87*w,ridge(0.165)],[x+w,ridge(0.12)],[x+w,lake]],
            "color":"#387679","color_slot":"hills"}),
        );
        out.push(json!({"type":"rect","x":x,"y":lake,"width":w,"height":y+h-lake,"fill":"#62B5B0","color_slot":"lake"}));
        for (t, len) in [(0.806, 0.12), (0.84, 0.075), (0.89, 0.15), (0.934, 0.06)] {
            out.push(
                json!({"type":"rect","x":sx-w*len/2.,"y":y+h*t,"width":w*len,"height":3.*s,
                "fill":"#FFECC2","color_slot":"sun"}),
            );
        }
        let tree = (w * 0.34).min(h * 0.48);
        for (px, factor) in [(0.08, 1.), (0.16, 0.71), (0.245, 0.48), (0.94, 0.78)] {
            let cx = x + w * px;
            let size = tree * factor;
            for i in 0..3 {
                let bottom = y + h - (2 - i) as f64 * size * 0.21;
                let half = size * (0.106 + i as f64 * 0.055);
                out.push(json!({"type":"smooth_fill","vertices":[[cx,bottom-size*0.58],[cx-half,bottom],[cx+half,bottom]],
                    "color":"#316569","color_slot":"pines"}));
            }
        }
        for pos in [1. / 3., 2. / 3.] {
            out.push(
                json!({"type":"rect","x":x+w*pos-4.*s,"y":y,"width":8.*s,"height":h,
                "fill":"#FFECC2","color_slot":"sash"}),
            );
        }
        if h > w * 1.45 {
            out.push(
                json!({"type":"rect","x":x,"y":y+h*0.72,"width":w,"height":8.*s,
                "fill":"#FFECC2","color_slot":"sash"}),
            );
        }
        out.push(
            json!({"type":"rect","x":x,"y":y+h*0.44,"width":w,"height":8.*s,
            "fill":"#FFECC2","color_slot":"sash"}),
        );
        out.push(
            json!({"type":"rect","x":x-21.*s,"y":y+h,"width":w+42.*s,"height":16.*s,
            "fill":"#A65532","color_slot":"sill"}),
        );
    }

    fn shell(&self) -> Vec<Value> {
        let mut out = Vec::new();
        let (w, h, s, f) = (self.w, self.h, self.scale, self.floor);
        let [left, _, width, _] = self.window;
        let base = f - 15. * s;
        let sill = self.ground - 156. * s;
        out.push(
            json!({"type":"smooth_fill","vertices":[[left,sill],[left+width,sill],
            [left+width+90.*s,base],[left+90.*s,base]],"color":"#FFCD82","color_slot":"light"}),
        );
        out.push(json!({"type":"rect","x":0,"y":base,"width":w,"height":h-base,"fill":"#80412C","color_slot":"wood"}));
        out.push(json!({"type":"rect","x":0,"y":f,"width":w,"height":h-f,"fill":"#C67447","color_slot":"floor"}));
        out.push(json!({"type":"smooth_fill","vertices":[[left+90.*s,f],[left+width+90.*s,f],
            [(left+width+260.*s).min(w),h],[left+260.*s,h]],"color":"#F5AA60","color_slot":"sunbeam"}));
        let boards = (w / (104. * s)).round();
        for i in 1..boards as usize {
            let x = i as f64 * w / boards;
            let end = w / 2. + (x - w / 2.) * 1.32;
            let t = if end < 0. {
                x / (x - end)
            } else if end > w {
                (w - x) / (end - x)
            } else {
                1.
            };
            out.push(
                json!({"type":"line","x1":x,"y1":f,"x2":end.clamp(0.,w),"y2":f+t*(h-f),
                "width":2.*s,"color":"#AA5636","color_slot":"boards"}),
            );
        }
        self.view(&mut out);
        out
    }
}

fn place(out: &mut Vec<Value>, mut items: Vec<Value>, frame: &Placement) -> Result<()> {
    for item in &mut items {
        frame.apply(item)?;
    }
    out.extend(items);
    Ok(())
}

pub(super) fn recipe(page: &Page, id: &str, edits: &Overrides) -> Result<(Vec<Step>, Slots)> {
    let furniture: Furniture = serde_json::from_str(page.source)?;
    let room = Room::new(page.width as f64, page.height as f64);
    let (w, h, s, g) = (room.w, room.h, room.scale, room.ground);
    let side_scale = (room.side / 222.).min(s);
    let plant_x = room.side / 2.;
    let end_x = w - plant_x;
    let floor = room.floor;
    let draw = |commands: Vec<Value>| Step {
        tool: Tool::Draw,
        arguments: json!({"composition_id":id,"commands":commands}),
    };
    let curves = |strokes: Vec<Value>| Step {
        tool: Tool::DrawCurves,
        arguments: json!({"composition_id":id,"units":"px","antialias":true,"strokes":strokes}),
    };

    let mut wall = room.shell();
    let (lamp_x, lamp_bottom, print_x, print_y, art_scale) = if room.stacked {
        let x = w * 0.844;
        let bottom = h * 0.23;
        // Keep the frame clear of both the light bulb and the tallest flower.
        let limit = (floor + 32. * s - 283. * side_scale).min(g - 225. * s);
        (
            x,
            bottom,
            x,
            (limit + bottom) / 2.,
            s.min((limit - bottom) / 198.),
        )
    } else {
        (w * 0.88, h * 0.287, w * 0.676, h * 0.25, s)
    };
    wall.push(
        json!({"type":"line","x1":lamp_x,"x2":lamp_x,"y1":0,"y2":lamp_bottom-75.*s,
        "width":5.*s,"color":"#3E2830"}),
    );
    place(
        &mut wall,
        furniture.lamp,
        &Placement::pin((800., 186.), (lamp_x, lamp_bottom), s),
    )?;
    place(
        &mut wall,
        furniture.print,
        &Placement::pin((640., 168.), (print_x, print_y), art_scale),
    )?;
    let mut steps = vec![draw(wall)];

    let plant = Placement::pin((116., 512.), (plant_x, floor + 29. * s), side_scale);
    let mut stems = vec![];
    let mut leaves = vec![];
    place(&mut stems, furniture.stems, &plant)?;
    place(&mut leaves, furniture.leaves, &plant)?;
    steps.push(draw(stems));
    steps.push(curves(leaves));
    let shadow = |x: f64, y: f64, r: f64| {
        json!({"type":"ellipse","cx":x,"cy":y,"rx":r,
        "ry":8.*s,"fill":"#8F4337","color_slot":"shadow"})
    };
    let mut objects = vec![
        shadow(plant_x, floor + 29. * s, 61. * side_scale),
        shadow(end_x, floor + 32. * s, 87. * side_scale),
        shadow(w / 2., g - 4. * s, 225. * s),
    ];
    place(&mut objects, furniture.pot, &plant)?;
    place(
        &mut objects,
        furniture.end_table,
        &Placement::pin((797., 518.), (end_x, floor + 32. * s), side_scale),
    )?;
    let coffee_y = (g + h) / 2. + 6. * s;
    place(
        &mut objects,
        furniture.rug,
        &Placement::pin((441., 598.), (w / 2., coffee_y), s),
    )?;
    let sofa = Placement::pin((433.5, 541.), (w / 2., g), s);
    place(&mut objects, furniture.sofa, &sofa)?;
    steps.push(draw(objects));
    let mut tail = vec![];
    place(&mut tail, furniture.tail, &sofa)?;
    steps.push(curves(tail));
    let mut coffee = vec![];
    place(
        &mut coffee,
        furniture.coffee,
        &Placement::pin((444., 598.), (w / 2., coffee_y), s),
    )?;
    steps.push(draw(coffee));
    let mut slots = edits.apply(&mut steps, page)?;
    slots.interior_layout = Some(json!({"window":room.window,"floor_y":floor,
        "sofa":[w/2.-244.5*s,g-225.*s,489.*s,225.*s],
        "stacked":room.stacked,"coffee_y":coffee_y}));
    Ok((steps, slots))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::starters::Starter;

    fn layouts() -> impl Iterator<Item = (Room, Vec<Step>)> {
        [
            (320, 800),
            (800, 320),
            (799, 640),
            (800, 640),
            (954, 640),
            (720, 720),
            (540, 960),
            (7680, 4320),
            (4320, 7680),
        ]
        .into_iter()
        .map(|(w, h)| {
            let mut page = Starter::Interior.page();
            (page.width, page.height) = (w, h);
            let (steps, _) = page.steps("room", &Overrides::default()).unwrap();
            (Room::new(w as f64, h as f64), steps)
        })
    }

    #[test]
    fn lamp_print_and_window_do_not_collide() {
        for (room, steps) in layouts() {
            let wall = steps[0].arguments["commands"].as_array().unwrap();
            let [x, _, w, _] = room.window;
            let print = wall
                .iter()
                .find(|c| {
                    c["type"] == "rect"
                        && c["fill"] == "#80412C"
                        && c["height"].as_f64().unwrap() > c["width"].as_f64().unwrap()
                        && c["x"].as_f64().unwrap() > x + w
                })
                .unwrap();
            let shade = wall.iter().find(|c| c["color"] == "#C7502F").unwrap();
            let left = shade["vertices"][3][0].as_f64().unwrap();
            let right = shade["vertices"][2][0].as_f64().unwrap();
            let bulb = wall
                .iter()
                .find(|c| c["type"] == "ellipse" && c["fill"] == "#FFF4D9")
                .unwrap();
            let bottom = bulb["cy"].as_f64().unwrap() + bulb["ry"].as_f64().unwrap();
            let px = print["x"].as_f64().unwrap();
            let py = print["y"].as_f64().unwrap();
            assert!(
                px > x + w + 10. * room.scale && left > x + w + 10. * room.scale && right < room.w
            );
            assert!(py + print["height"].as_f64().unwrap() < room.ground - 225. * room.scale);
            if room.stacked {
                assert!(bottom < py);
            } else {
                assert!(px + print["width"].as_f64().unwrap() < left);
            }
            let objects = steps[3].arguments["commands"].as_array().unwrap();
            for flower in objects.iter().filter(|c| c["fill"] == "#E17931") {
                let top = flower["cy"].as_f64().unwrap() - flower["ry"].as_f64().unwrap();
                assert!(top > bottom);
                if room.stacked {
                    assert!(top > py + print["height"].as_f64().unwrap());
                }
            }
        }
    }

    #[test]
    fn foliage_and_side_table_stay_in_their_own_floor_space() {
        for (room, steps) in layouts() {
            let leaves = steps[2].arguments["strokes"].as_array().unwrap();
            assert_eq!(leaves.len(), 6);
            for leaf in leaves {
                for point in leaf["points"].as_array().unwrap() {
                    let x = point[0].as_f64().unwrap();
                    assert!(x > 0. && x < room.side);
                }
            }
            let objects = steps[3].arguments["commands"].as_array().unwrap();
            let legs: Vec<_> = objects
                .iter()
                .filter(|c| {
                    c["type"] == "rect"
                        && c["fill"] == "#80412C"
                        && c["height"].as_f64().unwrap() > c["width"].as_f64().unwrap()
                })
                .collect();
            assert_eq!(legs.len(), 2);
            for leg in legs {
                let x = leg["x"].as_f64().unwrap();
                assert!(x > room.w - room.side && x + leg["width"].as_f64().unwrap() < room.w);
                let bottom = leg["y"].as_f64().unwrap() + leg["height"].as_f64().unwrap();
                assert!((bottom - room.floor - 32. * room.scale).abs() < 1e-6);
            }
        }
    }
}
