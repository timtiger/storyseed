//! A dry blending stump. Each contact exchanges loose graphite with a
//! less loaded spot ahead of it. Pressed graphite stays on the sheet.
use super::{lerp, Bed, Deposit, Point};

pub(super) fn drag(
    pixels: &mut [u8],
    bed: &mut Bed,
    width: usize,
    points: &[Point],
    radius: f32,
    opacity: f32,
) {
    if opacity == 0. {
        return;
    }
    // Space contacts by travel, independent of the density of input knots.
    let step = (radius * 0.22).max(1.);
    let mut start = points[0];
    let mut remaining = step;
    let mut sheet = Sheet {
        pixels,
        bed: &mut bed.deposits,
        ground: &mut bed.ground,
        width,
        residual: [[0.; 2]; 2],
    };
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let length = (b.x - a.x).hypot(b.y - a.y);
        if length == 0. {
            continue;
        }
        while remaining <= length {
            let t = remaining / length;
            let end = Point::new(
                lerp(a.x, b.x, t),
                lerp(a.y, b.y, t),
                lerp(a.pressure, b.pressure, t),
            );
            sheet.rub(start, end, radius, opacity);
            start = end;
            remaining += step;
        }
        remaining -= length;
    }
    sheet.rub(start, *points.last().unwrap(), radius, opacity);
}

struct Sheet<'a> {
    pixels: &'a mut [u8],
    bed: &'a mut [Deposit],
    ground: &'a mut super::lift::Ground,
    width: usize,
    residual: [[f32; 2]; 2],
}

impl Sheet<'_> {
    fn rub(&mut self, a: Point, b: Point, radius: f32, opacity: f32) {
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let distance = dx.hypot(dy);
        let load =
            0.5 * (a.pressure + b.pressure) * opacity * distance.min(1.) * (radius / 0.75).min(1.);
        // Smaller contributions cannot move even one unit of loose graphite.
        if load < 0.5 / (255. * 0.48) {
            return;
        }
        // Two travel distances soften the duplicate edge of a single offset.
        for (tap, (reach, weight)) in [(1., 0.48), (0.43, 0.35)].into_iter().enumerate() {
            // Carry fractional travel into the next contact. Rounding every
            // step independently biases short offsets and shallow slopes.
            let scale = reach / distance.min(1.);
            let [rx, ry] = self.residual[tap];
            let (tx, ty) = (dx * scale + rx, dy * scale + ry);
            let sx = tx.round() as i32;
            let sy = ty.round() as i32;
            self.residual[tap] = [tx - sx as f32, ty - sy as f32];
            if sx == 0 && sy == 0 {
                continue;
            }
            let x = (a.x + b.x - sx as f32) * 0.5;
            let y = (a.y + b.y - sy as f32) * 0.5;
            let r = radius.max(0.75);
            let w = self.width as i32;
            let h = (self.bed.len() / self.width) as i32;
            let left = ((x - r).floor() as i32).max(0).max(-sx);
            let right = ((x + r).ceil() as i32).min(w).min(w - sx);
            let top = ((y - r).floor() as i32).max(0).max(-sy);
            let bottom = ((y + r).ceil() as i32).min(h).min(h - sy);
            // Visit the leading edge first. A grain can only travel one
            // offset per pass, even along a row or across a band boundary.
            for row in top..bottom {
                let j = if sy > 0 {
                    bottom - 1 - (row - top)
                } else {
                    row
                };
                let v = (j as f32 + 0.5 - y) / r;
                for col in left..right {
                    let i = if sx > 0 {
                        right - 1 - (col - left)
                    } else {
                        col
                    };
                    let u = (i as f32 + 0.5 - x) / r;
                    let falloff = 1. - u * u - v * v;
                    if falloff <= 0. {
                        continue;
                    }
                    let src = (j * w + i) as usize;
                    let dst = ((j + sy) * w + i + sx) as usize;
                    let available = self.bed[src].loose.saturating_sub(self.bed[dst].loose);
                    if available == 0 {
                        continue;
                    }
                    let resistance = 1. - self.bed[dst].pressed as f32 / 255.;
                    let fraction = load * weight * falloff * falloff * resistance;
                    let moved = (available as f32 * fraction).round() as u8;
                    if moved == 0 {
                        continue;
                    }
                    self.ground.remember(self.pixels, (i + sx) as usize, (j + sy) as usize);
                    self.bed[src].loose -= moved;
                    self.bed[dst].loose += moved;
                    exchange(
                        self.pixels,
                        src * 4,
                        dst * 4,
                        moved as f32 / available as f32,
                    );
                }
            }
        }
    }
}

// Mix in premultiplied space so transparent layers don't acquire dark
// fringes. Round the alpha change once and apply it to both pixels.
fn exchange(p: &mut [u8], a: usize, b: usize, t: f32) {
    let (aa, ab) = (p[a + 3] as f32, p[b + 3] as f32);
    let delta = ((ab - aa) * t).round();
    for channel in 0..3 {
        let (i, j) = (a + channel, b + channel);
        let (ca, cb) = (p[i] as f32, p[j] as f32);
        if aa == ab {
            let d = ((cb - ca) * t).round();
            p[i] = (ca + d) as u8;
            p[j] = (cb - d) as u8;
        } else {
            let x = ca * aa;
            let y = cb * ab;
            p[i] = (lerp(x, y, t) / lerp(aa, ab, t)).round() as u8;
            p[j] = (lerp(y, x, t) / lerp(ab, aa, t)).round() as u8;
        }
    }
    p[a + 3] = (aa + delta) as u8;
    p[b + 3] = (ab - delta) as u8;
}
