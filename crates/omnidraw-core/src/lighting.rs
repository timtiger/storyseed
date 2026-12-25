//! Page-space lighting for closed silhouettes. Only the relief and penumbra
//! use a reduced grid. The actual contour is sampled at output resolution.
use super::{alpha_blend_pixel, parse_hex_rgb, BlendMode, Canvas, Point};
use anyhow::{ensure, Result};

// Even-odd fill with four vertical samples and exact horizontal overlap.
fn coverage(vertices: &[Point], x0: f32, y0: f32, step: f32, row: &mut [f32], xs: &mut Vec<f32>) {
    row.fill(0.);
    for s in 0..4 {
        let y = y0 + (s as f32 + 0.5) * step * 0.25;
        xs.clear();
        let mut a = &vertices[vertices.len() - 1];
        for b in vertices {
            if (a.y > y) != (b.y > y) {
                let t = (y - a.y) / (b.y - a.y);
                xs.push((a.x + t * (b.x - a.x) - x0) / step);
            }
            a = b;
        }
        xs.sort_unstable_by(f32::total_cmp);
        for pair in xs.chunks_exact(2) {
            let start = pair[0].floor() as usize;
            let end = (pair[1].ceil() as usize).min(row.len());
            for (x, pixel) in row.iter_mut().enumerate().take(end).skip(start) {
                let left = x as f32;
                *pixel += (pair[1].min(left + 1.) - pair[0].max(left)) * 0.25;
            }
        }
    }
}

// A rolling box filter with zero outside the silhouette. Transpose on
// write so the same pass can filter columns. Three boxes approximate a Gaussian.
fn blur_rows(src: &[f32], dst: &mut [f32], w: usize, h: usize, radius: usize) {
    for (y, row) in src.chunks_exact(w).enumerate() {
        let mut sum: f32 = row.iter().take(radius).sum();
        for x in 0..w {
            if x + radius < w {
                sum += row[x + radius];
            }
            if x > radius {
                sum -= row[x - radius - 1];
            }
            dst[x * h + y] = sum / (2 * radius + 1) as f32;
        }
    }
}

struct Field {
    width: usize,
    height: usize,
    values: Vec<f32>,
}

impl Field {
    fn blurred(mask: &[f32], width: usize, height: usize, radius: usize) -> Self {
        let mut values = mask.to_vec();
        let mut tmp = vec![0.; mask.len()];
        for _ in 0..3 {
            blur_rows(&values, &mut tmp, width, height, radius);
            blur_rows(&tmp, &mut values, height, width, radius);
        }
        Self {
            width,
            height,
            values,
        }
    }

    fn at(&self, x: f32, y: f32) -> f32 {
        if x < 0. || y < 0. || x >= (self.width - 1) as f32 || y >= (self.height - 1) as f32 {
            return 0.;
        }
        let i = y as usize * self.width + x as usize;
        let dx = x.fract();
        let sample = |i: usize| self.values[i] * (1. - dx) + self.values[i + 1] * dx;
        sample(i) * (1. - y.fract()) + sample(i + self.width) * y.fract()
    }
}

struct Relief {
    surface: Field,
    radius: f32,
    edge: Field,
    softness: f32,
    light: [f32; 2],
    color: [u8; 3],
    gloss: f32,
}

impl Relief {
    fn shade(&self, x: f32, y: f32) -> [u8; 3] {
        // Outward normal from the negative gradient of the softened mask.
        // The same slope bends around both convex edges and inward notches.
        // The tighter filter preserves narrow tips and provides the same
        // soft outline for the offset shadow and reflected edge light.
        let slope = |dx: f32, dy: f32| {
            let diff = |f: &Field| f.at(x - dx, y - dy) - f.at(x + dx, y + dy);
            diff(&self.surface) * self.radius * 1.12 + diff(&self.edge) * self.softness * 0.35
        };
        let nx = slope(1., 0.);
        let ny = slope(0., 1.);
        let nz = (1. - nx * nx - ny * ny).max(0.04).sqrt();
        let norm = (nx * nx + ny * ny + nz * nz).sqrt();
        let [nx, ny, nz] = [nx, ny, nz].map(|v| v / norm);
        let facing = nx * self.light[0] + ny * self.light[1];
        let diffuse = (0.8 * facing + 0.6 * nz).clamp(-1., 1.);
        let half = ((facing + 2. * nz) / 5.0_f32.sqrt()).clamp(0., 1.);
        let specular = self.gloss * half.powi(38);
        let value = 0.71 + 0.4 * diffuse;
        let rim = (1. - self.edge.at(x, y)).clamp(0., 0.5).powi(2) * (1. - diffuse);
        std::array::from_fn(|i| {
            let ambient = [4., 6., 14.][i] * (1. - diffuse) + [92., 68., 51.][i] * rim;
            let pigment = self.color[i] as f32 * value + ambient;
            let highlight = 0.12 * diffuse.max(0.).powi(3) + 0.77 * specular;
            (pigment + ([255., 250., 235.][i] - pigment) * highlight).round() as u8
        })
    }
}

impl Canvas {
    pub(super) fn smooth_fill(
        &mut self,
        vertices: &[Point],
        color: &str,
        opacity: f32,
    ) -> Result<()> {
        ensure!(
            color.is_ascii() && (0.0..=1.).contains(&opacity),
            "invalid smooth fill settings"
        );
        let [r, g, b] = parse_hex_rgb(color)?;
        let [x0, y0, x1, y1] = self.fill_bounds(vertices)?;
        let w = self.width as usize;
        let pixels = &mut self.active_layer_mut()?.pixels;
        let mut row = vec![0.; x1 - x0];
        let mut xs = Vec::new();
        for y in y0..y1 {
            coverage(vertices, x0 as f32, y as f32, 1., &mut row, &mut xs);
            for (x, &amount) in (x0..x1).zip(&row) {
                let a = (amount * opacity * 255.).round() as u8;
                if a > 0 {
                    alpha_blend_pixel(pixels, (y * w + x) * 4, [r, g, b, a], BlendMode::Normal);
                }
            }
        }
        Ok(())
    }

    pub(super) fn lit_fill(
        &mut self,
        vertices: &[Point],
        color: &str,
        opacity: f32,
        light: [f32; 2],
        shadow: bool,
        gloss: f32,
    ) -> Result<()> {
        let (w, h) = (self.width as usize, self.height as usize);
        let length = light[0].hypot(light[1]);
        ensure!(
            length.is_finite()
                && length > 0.
                && color.is_ascii()
                && (0.0..=1.).contains(&opacity)
                && (0.0..=1.).contains(&gloss),
            "invalid lit fill settings"
        );
        let light = light.map(|v| v / length);
        let color = parse_hex_rgb(color)?;
        let [x0, y0, x1, y1] = self.fill_bounds(vertices)?;
        if x1 <= x0 || y1 <= y0 || opacity == 0. {
            return Ok(());
        }
        let dx = x1 - x0;
        let dy = y1 - y0;
        let step = (dx.max(dy) as f32 / 512.).max(1.);
        let span = dx.min(dy) as f32 / step;
        let softness = (span * 0.045).round().max(1.) as usize;
        // Keep the first blur's full support so later passes don't clip the
        // slope near the bounding box. Leave room for the finite differences.
        let radius = (span * 0.23).round().max(1.) as usize;
        let pad = radius.max(3 * softness) + 2;
        let gw = (dx as f32 / step).ceil() as usize + 2 * pad;
        let gh = (dy as f32 / step).ceil() as usize + 2 * pad;
        let mut mask = vec![0.; gw * gh];
        let mut xs = Vec::new();
        for y in pad..gh - pad {
            coverage(
                vertices,
                x0 as f32,
                y0 as f32 + (y - pad) as f32 * step,
                step,
                &mut mask[y * gw + pad..(y + 1) * gw - pad],
                &mut xs,
            );
        }
        let relief = Relief {
            surface: Field::blurred(&mask, gw, gh, radius),
            radius: radius as f32 + 0.5,
            edge: Field::blurred(&mask, gw, gh, softness),
            softness: softness as f32 + 0.5,
            light,
            color,
            gloss,
        };
        let shift = span * 0.105;
        let margin = if shadow {
            ((shift + (3 * softness + 2) as f32) * step).ceil() as usize
        } else {
            0
        };
        let start = x0.saturating_sub(margin);
        let end = (x1 + margin).min(w);
        let mut row = vec![0.; end - start];
        let pixels = &mut self.active_layer_mut()?.pixels;
        for y in y0.saturating_sub(margin)..(y1 + margin).min(h) {
            if (y0..y1).contains(&y) {
                coverage(vertices, start as f32, y as f32, 1., &mut row, &mut xs);
            } else {
                row.fill(0.);
            }
            let v = (y as f32 - y0 as f32 + 0.5) / step + pad as f32 - 0.5;
            for (x, &amount) in (start..end).zip(&row) {
                let u = (x as f32 - x0 as f32 + 0.5) / step + pad as f32 - 0.5;
                let idx = (y * w + x) * 4;
                if shadow && amount < 1. {
                    let density = relief.edge.at(u + shift * light[0], v + shift * light[1]);
                    let a = (density * 86. * opacity * (1. - amount)).round() as u8;
                    if a > 0 {
                        alpha_blend_pixel(pixels, idx, [36, 24, 45, a], BlendMode::Normal);
                    }
                }
                let a = (amount * opacity * 255.).round() as u8;
                if a > 0 {
                    let [r, g, b] = relief.shade(u, v);
                    alpha_blend_pixel(pixels, idx, [r, g, b, a], BlendMode::Normal);
                }
            }
        }
        Ok(())
    }

    fn fill_bounds(&self, vertices: &[Point]) -> Result<[usize; 4]> {
        let (w, h) = (self.width as usize, self.height as usize);
        ensure!(vertices.len() >= 3, "fill needs at least three vertices");
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        for p in vertices {
            ensure!(
                (0.0..=w as f32 + 0.01).contains(&p.x) && (0.0..=h as f32 + 0.01).contains(&p.y),
                "fill requires points on the page"
            );
            x0 = x0.min(p.x.floor() as usize);
            y0 = y0.min(p.y.floor() as usize);
            x1 = x1.max((p.x.ceil() as usize).min(w));
            y1 = y1.max((p.y.ceil() as usize).min(h));
        }
        Ok([x0, y0, x1, y1])
    }
}
