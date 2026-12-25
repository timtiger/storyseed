//! A dry-on-dry watercolor approximation. Build one footprint per stroke
//! before depositing pigment, so overlapping dabs don't leave concentric rims.
use super::{
    alpha_blend_pixel, lerp,
    paper::{ease, noise},
    parse_hex_rgb, BlendMode, Canvas, Point,
};
use anyhow::{ensure, Result};

struct Footprint {
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    // Signed distance from the closest wet boundary, positive inside.
    field: Vec<f32>,
}

impl Footprint {
    fn new(points: &[Point], extent: f32, w: usize, h: usize) -> Self {
        let mut x = w;
        let mut y = h;
        let mut right = 0;
        let mut bottom = 0;
        for p in points {
            x = x.min((p.x - extent).floor() as usize);
            y = y.min((p.y - extent).floor() as usize);
            right = right.max((p.x + extent).ceil() as usize);
            bottom = bottom.max((p.y + extent).ceil() as usize);
        }
        let width = right.min(w).saturating_sub(x);
        let height = bottom.min(h).saturating_sub(y);
        Self {
            x,
            y,
            width,
            height,
            field: vec![f32::NEG_INFINITY; width * height],
        }
    }

    fn dab(&mut self, x: f32, y: f32, r: f32, margin: f32) {
        let cx = x - self.x as f32;
        let cy = y - self.y as f32;
        let bound = r + margin;
        let start = (cx - bound).floor() as usize;
        let end = self.width.min((cx + bound).ceil() as usize);
        if start >= end {
            return;
        }
        for row in (cy - bound).floor() as usize..self.height.min((cy + bound).ceil() as usize) {
            let dy = row as f32 + 0.5 - cy;
            let offset = row * self.width;
            for (i, dist) in self.field[offset + start..offset + end]
                .iter_mut()
                .enumerate()
            {
                let dx = (start + i) as f32 + 0.5 - cx;
                *dist = dist.max(r - (dx * dx + dy * dy).sqrt());
            }
        }
    }

    fn trace(&mut self, points: &[Point], radius: f32, margin: f32) {
        let tip = |p: &Point| (p.pressure * radius).max(0.65);
        let first = points[0];
        let mut last = (first.x, first.y, tip(&first));
        self.dab(last.0, last.1, last.2, margin);
        for pair in points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let len = (a.x - b.x).hypot(a.y - b.y);
            let steps = (len / (tip(&a).min(tip(&b)) * 0.18).max(0.5))
                .ceil()
                .max(1.) as usize;
            for i in 1..=steps {
                let t = i as f32 / steps as f32;
                let (x, y, r) = (
                    lerp(a.x, b.x, t),
                    lerp(a.y, b.y, t),
                    lerp(tip(&a), tip(&b), t),
                );
                let spacing = (r * 0.10).max(0.38);
                if (x - last.0).hypot(y - last.1) < spacing && (r - last.2).abs() < spacing * 0.5 {
                    continue;
                }
                self.dab(x, y, r, margin);
                last = (x, y, r);
            }
        }
        let end = points.last().unwrap();
        self.dab(end.x, end.y, tip(end), margin);
    }
}

impl Canvas {
    pub(super) fn watercolor(
        &mut self,
        points: &[Point],
        radius: f32,
        color: &str,
        opacity: f32,
        water: f32,
        grain: f32,
    ) -> Result<()> {
        let (w, h) = (self.width as usize, self.height as usize);
        ensure!(
            !points.is_empty()
                && points.iter().all(|p| (0.0..=w as f32 + 0.01).contains(&p.x)
                    && (0.0..=h as f32 + 0.01).contains(&p.y)
                    && (0.0..=1.).contains(&p.pressure)),
            "watercolor needs points on the page with pressure in 0..1"
        );
        ensure!(
            color.is_ascii()
                && radius > 0.
                && radius <= 2048.
                && [water, grain, opacity]
                    .iter()
                    .all(|v| (0.0..=1.).contains(v)),
            "invalid watercolor settings"
        );
        let rgb = parse_hex_rgb(color)?;
        if opacity == 0. {
            return Ok(());
        }
        // Scale paper features with page size, including supersampled exports.
        let paper = (w.min(h) as f32 / 720.).max(0.5);
        let spread = water * (radius * 0.17).min(12. * paper);
        let margin = spread * 3. + 2.;
        let mut mask = Footprint::new(points, radius + margin, w, h);
        mask.trace(points, radius, margin);
        let phase = points[0].x / paper * 0.13 + points[0].y / paper * 0.21;
        let layer = self.active_layer_mut()?;
        for row in 0..mask.height {
            let y = mask.y + row;
            let v = (y as f32 + 0.5) / paper;
            for col in 0..mask.width {
                let d = mask.field[row * mask.width + col];
                if d <= -margin {
                    continue;
                }
                let x = mask.x + col;
                let u = (x as f32 + 0.5) / paper;
                let coarse = noise(u / 32. + phase, v / 32. + phase);
                let pool = noise(u / 11. + phase, v / 11.);
                let fiber = noise(u / 2.7, v / 2.7);
                let tooth = noise(u / 1.13, v / 0.91);
                // Capillary spread depends on local paper and pigment deposits.
                let edge = d + spread * (0.72 + 0.68 * pool + 0.4 * fiber + 0.25 * tooth);
                let feather = 0.55 + spread * (0.4 + 0.3 * coarse);
                let coverage = ease((0.5 + edge / (2. * feather)).clamp(0., 1.));
                if coverage == 0. {
                    continue;
                }
                let rim = (1. - (edge - feather).abs() / (1. + spread * 0.9)).max(0.);
                let texture = grain * (0.28 * tooth + 0.19 * fiber);
                let pigment = (1. - 0.53 * water)
                    * (1. + water * (0.44 * coarse + 0.28 * pool) + texture)
                    + water * rim * 0.64;
                let alpha = (255. * opacity * coverage * pigment.clamp(0., 1.)).round() as u8;
                if alpha > 0 {
                    alpha_blend_pixel(
                        &mut layer.pixels,
                        (y * w + x) * 4,
                        [rgb[0], rgb[1], rgb[2], alpha],
                        BlendMode::Normal,
                    );
                }
            }
        }
        Ok(())
    }
}
