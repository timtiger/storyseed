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
                "width" | "height" | "rx" | "ry" | "radius" | "font_size" => 0.,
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

pub(super) fn arrange(page: &Page, steps: &mut [Step]) -> Result<()> {
    let (w, h) = (page.width as f64, page.height as f64);
    let design = page.starter.page();
    for step in steps {
        for cmd in step.arguments["commands"]
            .as_array_mut()
            .context("starter commands")?
        {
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
