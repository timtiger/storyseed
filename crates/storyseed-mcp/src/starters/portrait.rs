//! Frame the 640 × 760 bust without changing facial proportions.
use super::{responsive::Placement, Page, Step, Tool};
use anyhow::{bail, Context, Result};
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Default, Clone, Copy, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(super) enum Anchor {
    Left,
    #[default]
    Center,
    Right,
}

fn crop_shoulders(cmd: &mut Value, shirt: bool, w: f64, h: f64, extend: bool) -> Result<()> {
    let points = cmd["points"].as_array_mut().context("shoulder points")?;
    // Keep the native curve inputs on the sheet, including the hidden neck base.
    for p in points.iter_mut() {
        p[0] = json!(p[0].as_f64().context("shoulder x")?.clamp(0., w));
        p[1] = json!(p[1].as_f64().context("shoulder y")?.min(h));
    }
    if shirt && extend {
        // A narrow crop reaches both side edges. Preserve the shoulder tangents
        // and add straight sides down to the new hem.
        points.extend([json!([w, h]), json!([0., h])]);
        cmd["corners"] = json!([1, 3, 5, 7, 8, 9]);
    } else if shirt {
        points.first_mut().context("left hem")?[1] = json!(h);
        points.last_mut().context("right hem")?[1] = json!(h);
    }
    Ok(())
}

pub(super) fn arrange(page: &Page, steps: &mut [Step], anchor: Anchor) -> Result<Value> {
    let (w, h) = (page.width as f64, page.height as f64);
    // A narrow crop can lose 40 units at either shoulder, but never the hair.
    let scale = (w / 560.).min(h / 760.);
    let travel = ((w - 640. * scale) / 2.).clamp(0., w * 0.21);
    let cx = w / 2.
        + match anchor {
            Anchor::Left => -travel,
            Anchor::Center => 0.,
            Anchor::Right => travel,
        };
    let extra = (h - 760. * scale).max(0.);
    let top = extra * 0.20;
    let frame = Placement::pin((320., 0.), (cx, top), scale);
    for step in steps {
        let field = match step.tool {
            Tool::Draw => "commands",
            Tool::DrawCurves => "strokes",
            _ => bail!("unexpected portrait tool"),
        };
        let commands = step.arguments[field]
            .as_array_mut()
            .context("portrait commands")?;
        let mut buttons = Vec::new();
        for cmd in commands.iter_mut() {
            let block = cmd
                .as_object_mut()
                .context("portrait command")?
                .remove("block");
            frame.apply(cmd)?;
            match block.as_ref().and_then(Value::as_str) {
                None => {}
                Some(tag @ ("neck" | "shirt")) => {
                    crop_shoulders(cmd, tag == "shirt", w, h, extra > scale)?
                }
                Some("seam") => cmd["points"][2][1] = json!(h - 2. * scale),
                Some("button") => {
                    let mut y = cmd["cy"].as_f64().context("button y")? + 86. * scale;
                    while y + 16. * scale < h {
                        let mut next = cmd.clone();
                        next["cy"] = json!(y);
                        buttons.push(next);
                        y += 86. * scale;
                    }
                }
                Some(tag) => bail!("unknown portrait block {tag}"),
            }
        }
        commands.extend(buttons);
    }
    // Leave a margin between copy and the full shoulder span. Suppress
    // unusably narrow strips instead of suggesting a tiny text box.
    let margin = w * 0.05;
    let room = w / 2. + travel - 320. * scale - 2. * margin;
    let copy_area = match anchor {
        Anchor::Left if room >= w * 0.2 => Some([w - margin - room, h * 0.1, room, h * 0.8]),
        Anchor::Right if room >= w * 0.2 => Some([margin, h * 0.1, room, h * 0.8]),
        _ => None,
    };
    // Hair spans x=84..540, y=33..568 in the source.
    Ok(json!({"anchor":anchor,"choices":["left","center","right"],
        "head":[cx-236.*scale,top+33.*scale,456.*scale,535.*scale],
        "center_x":cx,"copy_area":copy_area}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::starters::{Overrides, Starter};

    #[test]
    fn framing_preserves_the_eyes_and_keeps_controls_on_canvas() {
        for (w, h) in [
            (640, 760),
            (560, 761),
            (560, 762),
            (320, 800),
            (800, 320),
            (720, 720),
            (1920, 1080),
        ] {
            let mut page = Starter::Portrait.page();
            (page.width, page.height) = (w, h);
            let (w, h) = (w as f64, h as f64);
            for anchor in [Anchor::Left, Anchor::Center, Anchor::Right] {
                let edits = Overrides {
                    starter_anchor: Some(anchor),
                    ..Default::default()
                };
                let (steps, slots) = page.steps("test", &edits).unwrap();
                let info = slots.portrait_layout.unwrap();
                let scale = info["head"][2].as_f64().unwrap() / 456.;
                let mut eyes = Vec::new();
                for step in steps {
                    if let Some(strokes) = step.arguments["strokes"].as_array() {
                        for stroke in strokes {
                            for p in stroke["points"].as_array().unwrap() {
                                assert!((0. ..=w).contains(&p[0].as_f64().unwrap()));
                                assert!((0. ..=h).contains(&p[1].as_f64().unwrap()));
                            }
                        }
                    }
                    if let Some(commands) = step.arguments["commands"].as_array() {
                        for cmd in commands {
                            if cmd["rx"]
                                .as_f64()
                                .is_some_and(|r| (r - 13. * scale).abs() < 1e-6)
                            {
                                assert_eq!(cmd["rx"], cmd["ry"]);
                                eyes.push((
                                    cmd["cx"].as_f64().unwrap(),
                                    cmd["cy"].as_f64().unwrap(),
                                ));
                            }
                        }
                    }
                }
                assert_eq!(eyes.len(), 2);
                assert!((eyes[1].0 - eyes[0].0 - 123. * scale).abs() < 1e-6);
                assert!((eyes[0].1 - eyes[1].1 - 8. * scale).abs() < 1e-6);
                if w <= h || matches!(anchor, Anchor::Center) {
                    assert!(info["copy_area"].is_null());
                } else {
                    assert!(info["copy_area"].is_array());
                }
            }
        }
    }

    #[test]
    fn invalid_anchors_and_other_scenes_are_rejected() {
        assert!(serde_json::from_value::<Overrides>(json!({"starter_anchor":"top"})).is_err());
        let edits = Overrides {
            starter_anchor: Some(Anchor::Left),
            ..Default::default()
        };
        assert!(!edits.is_empty());
        assert!(Starter::Comic.page().steps("test", &edits).is_err());
    }
}
