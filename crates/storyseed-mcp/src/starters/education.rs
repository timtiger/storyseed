//! A water-cycle plate with a separate, reflowable numbered key.
use super::{responsive::Placement, Overrides, Page, Slots, Step, Tool};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};

const INK: &str = "#10405D";

struct Process {
    key: &'static str,
    label: &'static str,
    arrow: [i32; 4],
    marker: [i32; 2],
}

// Coordinates share the landscape's original 960 x 436 frame (top at y=124).
const CYCLE: [Process; 4] = [
    Process {
        key: "evaporation",
        label: "蒸发 · 海水受热",
        arrow: [276, 490, 344, 260],
        marker: [248, 361],
    },
    Process {
        key: "condensation",
        label: "凝结 · 形成云滴",
        arrow: [443, 322, 443, 211],
        marker: [392, 290],
    },
    Process {
        key: "precipitation",
        label: "降水 · 雨落地面",
        arrow: [711, 221, 643, 366],
        marker: [757, 197],
    },
    Process {
        key: "runoff",
        label: "径流 · 汇入海洋",
        arrow: [676, 426, 487, 497],
        marker: [662, 519],
    },
];

fn marker(commands: &mut Vec<Value>, n: usize, x: f64, y: f64, radius: f64) {
    commands.push(
        json!({"type":"ellipse","cx":x,"cy":y,"rx":radius,"ry":radius,
        "fill":INK,"color_slot":"ink"}),
    );
    commands.push(
        json!({"type":"text","text":n.to_string(),"x":x,"y":y+radius*0.39,
        "font_size":radius*1.1,"align":"center","font_weight":"bold","color":"#FFFFFF"}),
    );
}

pub(super) fn recipe(page: &Page, id: &str, edits: &Overrides) -> Result<(Vec<Step>, Slots)> {
    let scale = page.width.min(page.height) as f64 / 640.;
    let (w, h) = (page.width as f64 / scale, page.height as f64 / scale);
    let side = 4 * page.width >= 5 * page.height;
    let tall = 2 * page.height >= 3 * page.width;
    let top = if tall { 142. } else { 108. };
    let bottom = h - if tall { 136. } else { 86. };
    let mut copy = vec![
        json!({"type":"text","slot":"title","text":"水的循环","font_size":42,"x":32,"y":top/2.+14.,
            "color":INK,"color_slot":"ink","align":"left","font_weight":"bold",
            "slot_width":w*0.59,"two_lines":[(top/2.) as u32,32]}),
        json!({"type":"text","slot":"subject","text":"自然科学   /   01","font_size":19,
            "x":w-32.,"y":top/2.+6.,"align":"right","font_weight":"bold","color":"#126E6A","slot_width":w*0.285}),
        json!({"type":"line","x1":32,"y1":top-8.,"x2":w-32.,"y2":top-8.,"color":"#9BD6DF","width":2}),
        json!({"type":"rect","x":0,"y":bottom,"width":w,"height":h-bottom,"fill":INK,"color_slot":"ink"}),
        json!({"type":"text","slot":"caption","text":"水蒸气冷却凝结成小水滴，降水落到地面后，一部分沿地表流回海洋。",
            "font_size":23,"x":w/2.,"y":(bottom+h)/2.+8.,"align":"center","color":"#FFFFFF",
            "slot_width":w-64.,"two_lines":[((bottom+h)/2.) as u32,24]}),
    ];
    // Reserve at least two 64-unit label rows before fitting the illustration.
    let cols = if side || tall { 1 } else { 2 };
    let right_width = (w * 0.32).max(280.);
    let available = if side { w - right_width - 48. } else { w };
    let art_h = if side {
        bottom - top - 22.
    } else {
        bottom - top - 174.
    };
    let span = available.min(art_h * 960. / 436.);
    let art_height = span * 436. / 960.;
    let x = (available - span) / 2.;
    let y = if side {
        (top + bottom - art_height) / 2.
    } else {
        top + 12.
    };
    let (left, start, width) = if side {
        (w - right_width - 24., top, right_width)
    } else {
        (24., y + art_height + 6., w - 48.)
    };
    let row = (bottom - start) * cols as f64 / 4.;
    let cell = (width + 14.) / cols as f64;
    let mut art: Vec<Step> = serde_json::from_str(page.source)?;
    let marks = art.last_mut().context("missing landscape")?.arguments["commands"]
        .as_array_mut()
        .context("water cycle foreground")?;
    for (i, process) in CYCLE.iter().enumerate() {
        let key = process.key;
        ensure!(
            !edits
                .starter_text
                .get(key)
                .is_some_and(|s| s.trim().is_empty()),
            "starter_text.{key} requires a non-empty explanation"
        );
        let [x1, y1, x2, y2] = process.arrow;
        marks.push(json!({"type":"arrow","x1":x1,"y1":y1,"x2":x2,"y2":y2,
            "width":7,"head_size":23,"color":INK,"color_slot":"ink"}));
        let [mx, my] = process.marker;
        marker(marks, i + 1, mx.into(), my.into(), 28.);

        let cx = left + (i % cols) as f64 * cell;
        let cy = start + (i / cols) as f64 * row + row / 2.;
        let size = (row * 0.29).clamp(19., 32.);
        copy.push(
            json!({"type":"rect","x":cx,"y":cy-row/2.+7.,"width":cell-14.,
            "height":row-14.,"radius":14,"fill":"#FFFFFF"}),
        );
        marker(&mut copy, i + 1, cx + 34., cy, 20.);
        copy.push(
            json!({"type":"text","slot":key,"text":process.label,"x":cx+68.,"y":cy+size*0.34,
            "font_size":size,"font_weight":"bold","align":"left","color":INK,"color_slot":"ink",
            "slot_width":cell-98.,"two_lines":[cy.round() as u32,size.floor() as u32]}),
        );
    }
    // Apply one transform to the illustration, river, arrows and their numbers.
    let frame = Placement::pin((0., 124.), (x * scale, y * scale), span * scale / 960.);
    for step in &mut art {
        step.arguments["composition_id"] = json!(id);
        let field = if matches!(step.tool, Tool::DrawCurves) {
            "strokes"
        } else {
            "commands"
        };
        for cmd in step.arguments[field]
            .as_array_mut()
            .context("landscape commands")?
        {
            frame.apply(cmd)?;
        }
    }
    art.insert(
        0,
        Step {
            tool: Tool::Draw,
            arguments: json!({"composition_id":id,"commands":copy}),
        },
    );
    let mut slots = edits.apply(&mut art, page)?;
    let paper = Placement::pin((0., 0.), (0., 0.), scale);
    for cmd in art[0].arguments["commands"]
        .as_array_mut()
        .context("legend commands")?
    {
        paper.apply(cmd)?;
    }
    slots.education = Some(
        json!({"layout":if side {"side"} else if tall {"list"} else {"grid"},
        "labels":CYCLE.each_ref().map(|p|p.key),"diagram":[x*scale,y*scale,span*scale,art_height*scale]}),
    );
    Ok((art, slots))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::starters::Starter;

    #[test]
    fn markers_clear_every_arrow_including_the_head() {
        // Uniform placement preserves these distances across layouts.
        let (steps, _) = recipe(&Starter::Education.page(), "id", &Overrides::default()).unwrap();
        let marks = steps.last().unwrap().arguments["commands"]
            .as_array()
            .unwrap();
        for dot in marks.iter().filter(|c| c["type"] == "ellipse") {
            for arrow in marks.iter().filter(|c| c["type"] == "arrow") {
                let x = arrow["x1"].as_f64().unwrap();
                let y = arrow["y1"].as_f64().unwrap();
                let dx = arrow["x2"].as_f64().unwrap() - x;
                let dy = arrow["y2"].as_f64().unwrap() - y;
                let u = dot["cx"].as_f64().unwrap() - x;
                let v = dot["cy"].as_f64().unwrap() - y;
                let t = ((dx * u + dy * v) / (dx * dx + dy * dy)).clamp(0., 1.);
                let distance = (u - t * dx).hypot(v - t * dy);
                assert!(
                    distance
                        > dot["rx"].as_f64().unwrap() + arrow["head_size"].as_f64().unwrap() / 2.
                );
            }
        }
    }

    #[test]
    fn wrapping_an_explanation_leaves_the_plate_unchanged() {
        let mut page = Starter::Education.page();
        page.width = 320;
        page.height = 320;
        let edits = serde_json::from_value(json!({"starter_text":{
            "condensation":"水蒸气遇冷后凝结成细小的水滴"
        }}))
        .unwrap();
        let base = page.instructions(false, &Overrides::default()).unwrap();
        let changed = page.instructions(false, &edits).unwrap();
        assert_eq!(base["education"], changed["education"]);
        for i in 1..base["steps"].as_array().unwrap().len() {
            assert_eq!(base["steps"][i], changed["steps"][i]);
        }
        let commands = changed["steps"][0]["arguments"]["commands"]
            .as_array()
            .unwrap();
        assert!(commands.windows(2).any(|pair| {
            let a = pair[0]["text"].as_str().unwrap_or_default();
            let b = pair[1]["text"].as_str().unwrap_or_default();
            !a.is_empty()
                && !b.is_empty()
                && format!("{a}{b}") == edits.starter_text["condensation"]
        }));
    }
}
