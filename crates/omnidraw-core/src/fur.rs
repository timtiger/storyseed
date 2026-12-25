//! Deterministic tapered fibers distributed by the guide's arc length.
use super::{alpha_blend_pixel, deterministic_hash, lerp, parse_hex_rgb, BlendMode, Canvas, Point};
use anyhow::{ensure, Result};

struct Fiber {
    root: [f32; 2],
    delta: [f32; 2],
    radius: f32,
    bend: f32,
    color: [u8; 3],
    opacity: f32,
}

impl Fiber {
    // Scan across the shorter axis of each fiber. The parabolic offset is
    // zero at the root and tip. Integrating pixel overlap keeps fine tips visible.
    fn draw(&self, pixels: &mut [u8], size: [usize; 2]) {
        let major = usize::from(self.delta[1].abs() > self.delta[0].abs());
        let minor = 1 - major;
        let span = self.delta[major];
        if span.abs() < 0.001 {
            return;
        }
        let a = self.root[major];
        let b = a + span;
        let start = a.min(b).floor() as usize;
        let end = (a.max(b).ceil() as usize).min(size[major]);
        let slope = self.delta[minor] / span;
        let radius = self.radius * (1. + slope * slope).sqrt();
        for i in start..end {
            let low = (i as f32).max(a.min(b));
            let high = (i as f32 + 1.).min(a.max(b));
            let t = ((low + high) * 0.5 - a) / span;
            let center = self.root[minor] + self.delta[minor] * t + self.bend * (4. * t * (1. - t));
            let half = radius * (1. - t) * (0.86 + 1.3 * t);
            let left = center - half;
            let right = center + half;
            for j in left.floor() as usize..(right.ceil() as usize).min(size[minor]) {
                let coverage = (right.min(j as f32 + 1.) - left.max(j as f32)) * (high - low);
                let alpha = (coverage * self.opacity * 255.).round() as u8;
                if alpha == 0 {
                    continue;
                }
                let (x, y) = if major == 0 { (i, j) } else { (j, i) };
                let [r, g, b] = self.color;
                alpha_blend_pixel(
                    pixels,
                    (y * size[0] + x) * 4,
                    [r, g, b, alpha],
                    BlendMode::Normal,
                );
            }
        }
    }
}

impl Canvas {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fur(
        &mut self,
        points: &[Point],
        length: f32,
        color: &str,
        opacity: f32,
        strands: u16,
        right: bool,
        seed: u32,
    ) -> Result<()> {
        let size = [self.width as usize, self.height as usize];
        ensure!(
            points.len() >= 2
                && points
                    .iter()
                    .all(|p| (0.0..=self.width as f32 + 0.01).contains(&p.x)
                        && (0.0..=self.height as f32 + 0.01).contains(&p.y)
                        && (0.0..=1.).contains(&p.pressure)),
            "fur needs a guide on the page and pressure in 0..1"
        );
        ensure!(
            color.is_ascii()
                && (1..=512).contains(&strands)
                && length > 0.
                && length <= 4096.
                && (0.0..=1.).contains(&opacity),
            "invalid fur settings"
        );
        let rgb = parse_hex_rgb(color)?;
        let mut distances = vec![0.];
        for pair in points.windows(2) {
            distances.push(
                distances.last().unwrap() + (pair[1].x - pair[0].x).hypot(pair[1].y - pair[0].y),
            );
        }
        let total = *distances.last().unwrap();
        ensure!(total > 0., "fur guide has no length");
        let spacing = total / f32::from(strands);
        let side = if right { -1. } else { 1. };
        let layer = self.active_layer_mut()?;
        for i in 0..u32::from(strands) {
            let random = |channel: u32| {
                (deterministic_hash(seed.wrapping_add(i * 8 + channel)) >> 8) as f32 / 16_777_216.
            };
            let target = (i as f32 + 0.15 + random(1) * 0.7) * spacing;
            let j = distances.partition_point(|&s| s < target).max(1);
            let span = distances[j] - distances[j - 1];
            if span <= 0. {
                continue;
            }
            let (a, b) = (points[j - 1], points[j]);
            let t = (target - distances[j - 1]) / span;
            let (x, y) = (lerp(a.x, b.x, t), lerp(a.y, b.y, t));
            // Normalize from the segment itself, avoiding cancellation in
            // accumulated distances on long, densely sampled guides.
            let norm = (b.x - a.x).hypot(b.y - a.y);
            if norm == 0. {
                continue;
            }
            let (dx, dy) = ((b.x - a.x) / norm, (b.y - a.y) / norm);
            let strand = length * lerp(a.pressure, b.pressure, t) * (0.62 + 0.51 * random(2));
            let lean = 0.45 + 0.70 * random(3);
            let outward = side * strand / (1. + lean * lean).sqrt();
            let forward = outward.abs() * lean;
            Fiber {
                root: [x, y],
                delta: [forward * dx + outward * dy, forward * dy - outward * dx],
                radius: spacing.min(strand * 0.19) * (0.23 + 0.52 * random(4)),
                bend: strand * (random(5) - 0.5) * 0.22,
                color: rgb,
                opacity: opacity * (0.56 + 0.44 * random(6)),
            }
            .draw(&mut layer.pixels, size);
        }
        Ok(())
    }
}
