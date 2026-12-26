//! Lay out editable groups in design space, then emit native drawing commands.
use super::{Page, Starter, Step};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};

pub(super) struct Placement {
    x: f64,
    y: f64,
    scale: f64,
}

impl Placement {
    // Map a design anchor to its destination without changing aspect ratio.
    pub(super) fn pin((u, v): (f64, f64), (x, y): (f64, f64), scale: f64) -> Self {
        Self {
            x: x - u * scale,
            y: y - v * scale,
            scale,
        }
    }

    pub(super) fn apply(&self, cmd: &mut Value) -> Result<()> {
        for (key, val) in cmd.as_object_mut().context("starter command")? {
            let offset = match key.as_str() {
                "x" | "cx" | "x1" | "x2" => self.x,
                "y" | "cy" | "y1" | "y2" => self.y,
                "width" | "height" | "rx" | "ry" | "radius" | "font_size" | "head_size" => 0.,
                "vertices" | "points" => {
                    for point in val.as_array_mut().context("polygon vertices")? {
                        for (i, delta) in [self.x, self.y].into_iter().enumerate() {
                            point[i] =
                                json!(point[i].as_f64().context("point")? * self.scale + delta);
                        }
                    }
                    continue;
                }
                _ => continue,
            };
            *val = json!(val.as_f64().context("numeric drawing field")? * self.scale + offset);
        }
        Ok(())
    }
}

fn poster(block: &str, cmd: &mut Value, w: f64, h: f64) -> Result<Placement> {
    let pin = Placement::pin;
    // Give short venue/time labels more weight on compact layouts. Keep
    // long replacements within their original half of the footer.
    if block == "details" && w * 4. != h * 3. {
        let text = cmd["text"].as_str().context("footer text")?;
        let width = storyseed_core::Canvas::measure_text_width_str(text, 19., false);
        cmd["font_size"] = json!((19. * 285. / width.max(285.)).floor().max(14.));
    }
    if w >= 1.25 * h {
        // The left column shares a single margin for the title and event details.
        let s = (w * 0.40 / 596.).min(h / 640.);
        let left = w * 0.05;
        return Ok(match block {
            "heading" => {
                cmd["align"] = json!("left");
                pin((360., 140.), (left, h * 0.36), s)
            }
            "footer" | "details" => pin((62., 867.), (left, h * 0.69), s),
            "art" | "waves" => {
                // Both sea polygons end at this seam. Snap it to a pixel
                // boundary so their antialiased edges don't leave a hairline.
                let span = (w * 0.52).min(h * 720. / 615.).round();
                pin((720., 508.), (w, h * 0.50), span / 720.)
            }
            _ => bail!("unexpected poster block {block}"),
        });
    }
    // Keep the sun round. Only the coastline extends to the page edges.
    let s = (w / 720.).min(h / 960.);
    let extra = h - s * 960.;
    let middle = pin((360., 0.), (w / 2., extra / 2.), s);
    Ok(match block {
        "heading" => pin((360., 0.), (w / 2., extra * 0.22), (w / 720.).min(h / 905.)),
        "footer" | "details" => pin(
            (360., 867.),
            (w / 2., 867. * s + extra * 0.78),
            (w / 720.).min(h / 760.),
        ),
        "art" => middle,
        "waves" => {
            for point in cmd["vertices"].as_array_mut().context("wave outline")? {
                let x = point[0].as_f64().context("wave x")?;
                if x == 0. || x == 720. {
                    point[0] = json!(360. + (x - 360.) * w / (720. * s));
                }
            }
            middle
        }
        _ => bail!("unexpected poster block {block}"),
    })
}

fn ui(block: &str, cmd: &mut Value, w: f64, h: f64) -> Result<Placement> {
    let pin = Placement::pin;
    let columns = w >= h * 0.85;
    let s = if columns {
        (w / 900.).min(h / 530.)
    } else {
        (w / 480.).min(h / 750.)
    };
    let width = w / s;
    let height = h / s;
    let left = (width - if columns { 900. } else { 480. }) / 2.;
    let at = |x, y| pin((0., 0.), ((left + x) * s, y * s), s);
    if block == "frame" {
        cmd["width"] = json!(width - 36.);
        cmd["height"] = json!(height - 32.);
        return Ok(pin((0., 0.), (0., 0.), s));
    }
    if block == "clock" {
        return Ok(at(0., 0.));
    }
    if block == "status" {
        return Ok(at(if columns { 420. } else { 0. }, 0.));
    }
    if !columns {
        let space = height - 800.;
        return Ok(match block {
            "heading" => at(0., space.max(0.) * 0.16),
            "card" => at(0., space * 0.42),
            "schedule" => at(0., space * 0.80),
            "button" => at(0., space),
            _ => bail!("unexpected ui block {block}"),
        });
    }
    // Center the two columns together. Taller tablets have room for a larger
    // heading and a full-width action below the itinerary.
    let full_button = height >= 710.;
    let body = if full_button { 390. } else { 283. };
    let title_scale = ((height - body - 138.) / 110.).clamp(1., 1.95);
    let gap = (height - body - 122. - 100. * title_scale) / 3.;
    let top = height - body - 49. - gap;
    Ok(match block {
        "heading" => pin(
            (46., 78.),
            ((left + 46.) * s, (73. + gap) * s),
            s * title_scale,
        ),
        "card" => at(0., top - 207.),
        "schedule" => at(420., top - 515. + if full_button { 56. } else { 0. }),
        "button" if full_button => {
            if cmd["type"] == "rect" {
                cmd["width"] = json!(808);
            } else {
                cmd["x"] = json!(450);
            }
            at(0., top + body - 60. - 691.)
        }
        "button" => at(420., top + body - 60. - 691.),
        _ => bail!("unexpected ui block {block}"),
    })
}

// The bottle, label and fruit share one transform. Reuse the fitted label
// lines for the larger wordmark so both copies always have the same breaks.
fn product(commands: &mut Vec<Value>, w: f64, h: f64) -> Result<()> {
    let pin = Placement::pin;
    let art = (360., 337.);
    let name = (360., 408.);
    let footer = (360., 668.);
    let wide = w >= h * 1.25;
    let tall = h >= w * 1.25;
    // Both lines use the same scale, limited by the longer line and the gap
    // available below the headline or bottle.
    let mut caption_width = 1.0_f64;
    for cmd in commands.iter().filter(|c| c["block"] == "caption") {
        let text = cmd["text"].as_str().context("product caption")?;
        let size = cmd["font_size"].as_f64().context("caption size")? as f32;
        let width = storyseed_core::Canvas::measure_text_width_str(
            text,
            size,
            cmd["font_weight"] == "bold",
        );
        caption_width = caption_width.max(width as f64);
    }
    let (bottle, headline, caption) = if wide {
        (
            pin(art, (w * 0.72, h * 0.48), (w * 0.49 / 545.).min(h / 650.)),
            Some(pin(
                name,
                (w * 0.235, h * 0.415),
                (w * 0.36 / 152.).min(h / 265.),
            )),
            pin(
                footer,
                (w * 0.235, h * 0.675),
                (w * 0.37 / caption_width).min(h / 480.),
            ),
        )
    } else if tall {
        (
            pin(art, (w * 0.5, h * 0.54), (w / 635.).min(h / 880.)),
            Some(pin(
                name,
                (w * 0.5, h * 0.125),
                (w * 0.8 / 152.).min(h / 450.),
            )),
            pin(
                footer,
                (w * 0.5, h * 0.916),
                (w * 0.8 / caption_width).min(w / 470.).min(h / 660.),
            ),
        )
    } else {
        let scale = (w / 650.).min(h / 720.);
        (
            pin(art, (w * 0.5, h * 337. / 720.), scale),
            None,
            pin(footer, (w * 0.5, h * 668. / 720.), scale),
        )
    };
    let mut title = Vec::new();
    for cmd in commands.iter_mut() {
        let block = cmd
            .as_object_mut()
            .context("product command")?
            .remove("block");
        match block.as_ref().and_then(Value::as_str) {
            Some("caption") => caption.apply(cmd)?,
            Some("brand") => {
                if let Some(transform) = &headline {
                    let mut line = cmd.clone();
                    transform.apply(&mut line)?;
                    title.push(line);
                }
                bottle.apply(cmd)?;
            }
            None => bottle.apply(cmd)?,
            Some(other) => bail!("unexpected product block {other}"),
        }
    }
    if wide {
        commands.push(json!({
            "type":"line", "x1":w*0.195, "x2":w*0.275, "y1":h*0.57, "y2":h*0.57,
            "width":h/180., "color":title.first().context("missing brand")?["color"]
        }));
    }
    commands.extend(title);
    Ok(())
}

pub(super) fn arrange(page: &Page, steps: &mut [Step]) -> Result<()> {
    let (w, h) = (page.width as f64, page.height as f64);
    let design = page.starter.page();
    for step in steps {
        let commands = step.arguments["commands"]
            .as_array_mut()
            .context("starter commands")?;
        if matches!(page.starter, Starter::Product) {
            product(commands, w, h)?;
            continue;
        }
        for cmd in commands {
            let tag = cmd
                .as_object_mut()
                .context("draw command")?
                .remove("block")
                .context("missing layout block")?;
            let block = tag.as_str().context("invalid layout block")?;
            if page.width == design.width && page.height == design.height {
                continue;
            }
            match page.starter {
                Starter::Poster => poster(block, cmd, w, h)?,
                Starter::Ui => ui(block, cmd, w, h)?,
                _ => bail!("unsupported responsive starter"),
            }
            .apply(cmd)?;
        }
    }
    Ok(())
}
