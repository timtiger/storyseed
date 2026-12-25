//! A kneaded eraser lifts loose graphite without laying down a light pigment.
use super::{lerp, segments, Bed, Point};
use crate::paper::{ease, noise};
use std::sync::Arc;

const TILE: usize = 32;
type Rgba = [u8; 4];

#[derive(Debug, Clone)]
enum Tile {
    Solid(Rgba),
    Painted(Arc<[Rgba; TILE * TILE]>),
}

/// Capture the surface before the first contact in each tile. A smudge
/// entering an untouched tile must capture it too. Rebuilt on replay.
#[derive(Debug, Clone)]
pub(super) struct Ground {
    width: usize,
    columns: usize,
    tiles: Vec<Option<Tile>>,
}

impl Ground {
    pub(super) fn new(width: usize, height: usize) -> Self {
        let columns = width.div_ceil(TILE);
        Self {
            width,
            columns,
            tiles: vec![None; columns * height.div_ceil(TILE)],
        }
    }

    pub(super) fn remember(&mut self, pixels: &[u8], x: usize, y: usize) {
        let slot = &mut self.tiles[y / TILE * self.columns + x / TILE];
        if slot.is_none() {
            *slot = Some(capture(
                pixels,
                self.width,
                x / TILE * TILE,
                y / TILE * TILE,
            ));
        }
    }

    fn original(&self, x: usize, y: usize) -> Rgba {
        match self.tiles[y / TILE * self.columns + x / TILE]
            .as_ref()
            .expect("missing graphite ground")
        {
            Tile::Solid(color) => *color,
            Tile::Painted(data) => data[y % TILE * TILE + x % TILE],
        }
    }
}

#[cold]
fn capture(pixels: &[u8], width: usize, x: usize, y: usize) -> Tile {
    let start = (y * width + x) * 4;
    let first: Rgba = pixels[start..start + 4].try_into().unwrap();
    let columns = TILE.min(width - x);
    let rows = TILE.min(pixels.len() / (4 * width) - y);
    let row = |j: usize| {
        let i = start + j * width * 4;
        &pixels[i..i + columns * 4]
    };
    if (0..rows).all(|j| row(j).chunks_exact(4).all(|p| p == first)) {
        return Tile::Solid(first);
    }
    let mut block = [first; TILE * TILE];
    for j in 0..rows {
        for (other, p) in block[j * TILE..].iter_mut().zip(row(j).chunks_exact(4)) {
            other.copy_from_slice(p);
        }
    }
    Tile::Painted(Arc::new(block))
}

// Mix with the actual underlying surface in premultiplied space. On an
// empty layer this decreases alpha without whitening the remaining pigment.
fn restore(p: &mut [u8], base: Rgba, amount: f32) {
    let a = p[3] as f32 * (1. - amount);
    let b = base[3] as f32 * amount;
    if (a + b).round() <= 0. {
        p.copy_from_slice(&base);
        return;
    }
    for i in 0..3 {
        p[i] = ((a * p[i] as f32 + b * base[i] as f32) / (a + b)).round() as u8;
    }
    p[3] = (a + b).round() as u8;
}

// Below a few pixels, integrate the soft edge over a one-pixel interval
// across the stroke. Its profile is ease(1-t²) = 1 - 3t⁴ + 2t⁶.
fn contact(dist2: f32, radius: f32) -> f32 {
    if radius >= 5. {
        return ease((1. - dist2 / (radius * radius)).max(0.));
    }
    let integral = |t: f32| {
        let x = t.clamp(-1., 1.);
        x * (1. + x.powi(4) * (-0.6 + (2. / 7.) * x * x))
    };
    let d = dist2.sqrt();
    (radius * (integral((d + 0.5) / radius) - integral((d - 0.5) / radius))).clamp(0., 1.)
}

// Repeated contacts remove a fraction of what remains at the same point.
// Integrate *after* compounding, otherwise each pass also lifts graphite
// outside the part of the pixel that the thin eraser actually touched.
fn retrace(dist2: f32, radius: f32, strength: f32, passes: u8) -> f32 {
    let removed = |t: f32| {
        let fraction = strength * ease((1. - t * t).max(0.));
        1. - (1. - fraction).powi(passes as i32)
    };
    let d = dist2.sqrt();
    if radius >= 12. {
        return removed(d / radius);
    }
    // Eight-point Gauss-Legendre on each side of the centre, clipping
    // to the footprint so even a subpixel highlight gets sampled.
    let integrate = |a: f32, b: f32| {
        let mid = (a + b) * 0.5;
        let half = (b - a) * 0.5;
        let pair = |x: f32| removed(mid - half * x) + removed(mid + half * x);
        half * (0.362_683_77 * pair(0.183_434_64)
            + 0.313_706_64 * pair(0.525_532_4)
            + 0.222_381_04 * pair(0.796_666_5)
            + 0.101_228_535 * pair(0.960_289_84))
    };
    let lo = ((d - 0.5) / radius).clamp(-1., 1.);
    let hi = ((d + 0.5) / radius).min(1.);
    let area = if lo < 0. {
        integrate(0., -lo) + integrate(0., hi)
    } else {
        integrate(lo, hi)
    };
    (radius * area).clamp(0., 1.)
}

pub(super) fn apply(
    pixels: &mut [u8],
    bed: &mut Bed,
    points: &[Point],
    radius: f32,
    opacity: f32,
    passes: u8,
) {
    if opacity == 0. {
        return;
    }
    let w = bed.ground.width;
    let h = bed.deposits.len() / w;
    let scale = w.min(h) as f32 / 640.;
    let path = segments(points);
    let margin = radius + 0.5;
    let mut mask = Vec::<f32>::new();
    let mut footprint = Vec::new();
    let mut active = Vec::new();
    let low = points
        .iter()
        .map(|p| (p.y - margin) as usize)
        .min()
        .unwrap();
    let high = points
        .iter()
        .map(|p| (p.y + margin).ceil() as usize)
        .max()
        .unwrap()
        .min(h);
    // Maximum contact per stroke, even at joins. Only a new stroke can
    // lift another coat. No per-canvas eraser mask or sampling-rate buildup.
    for top in (low..high).step_by(TILE) {
        let bottom = high.min(top + TILE);
        active.clear();
        let (mut left, mut right) = (w, 0);
        for s in &path {
            let (a, b) = (s.a, s.b);
            let y0 = top.max((a.y.min(b.y) - margin) as usize);
            let y1 = bottom.min((a.y.max(b.y) + margin).ceil() as usize);
            if y0 >= y1 {
                continue;
            }
            let x0 = (a.x.min(b.x) - margin) as usize;
            let x1 = w.min((a.x.max(b.x) + margin).ceil() as usize);
            left = left.min(x0);
            right = right.max(x1);
            active.push((s, x0..x1, y0..y1));
        }
        if left >= right {
            continue;
        }
        let stride = right - left;
        mask.clear();
        mask.resize(stride * (bottom - top), 0.);
        if passes > 1 {
            footprint.resize(mask.len(), (0., 0., 0.));
        }
        for (s, xs, ys) in &active {
            let (a, b) = (s.a, s.b);
            let (tx, ty) = ((b.x - a.x) / s.length, (b.y - a.y) / s.length);
            for y in ys.clone() {
                let v = y as f32 + 0.5 - a.y;
                for x in xs.clone() {
                    let u = x as f32 + 0.5 - a.x;
                    let d = (u * tx + v * ty).clamp(0., s.length);
                    let dist2 = (u - d * tx).powi(2) + (v - d * ty).powi(2);
                    if dist2 >= margin * margin {
                        continue;
                    }
                    let force = lerp(a.pressure, b.pressure, d / s.length).clamp(0., 1.);
                    let r = radius * (0.52 + 0.48 * force);
                    let i = (y - top) * stride + x - left;
                    let weight = force * contact(dist2, r);
                    if weight > mask[i] {
                        mask[i] = weight;
                        if passes > 1 {
                            footprint[i] = (dist2, r, force);
                        }
                    }
                }
            }
        }
        for (i, &contact) in mask.iter().enumerate() {
            if contact == 0. {
                continue;
            }
            let (x, y) = (left + i % stride, top + i / stride);
            let pos = y * w + x;
            let deposit = &mut bed.deposits[pos];
            if deposit.loose == 0 {
                continue;
            }
            let relief = noise(
                (x as f32 + 0.5) / (2.7 * scale),
                (y as f32 + 0.5) / (1.8 * scale),
            );
            let catch = 0.88 + 0.12 * relief;
            let resistance = 1. - 0.8 * deposit.pressed as f32 / 255.;
            let amount = if passes == 1 {
                opacity * contact * catch * resistance
            } else {
                let (dist2, r, force) = footprint[i];
                retrace(dist2, r, opacity * force * catch * resistance, passes)
            };
            let removed = (deposit.loose as f32 * amount).round() as u8;
            if removed == 0 {
                continue;
            }
            restore(
                &mut pixels[pos * 4..pos * 4 + 4],
                bed.ground.original(x, y),
                amount,
            );
            deposit.loose -= removed;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{contact, retrace};

    #[test]
    fn retracing_keeps_partial_coverage_at_different_pixel_offsets() {
        for passes in [2, 4, 8] {
            for radius in [0.15_f32, 0.5, 1., 2.25, 7.8] {
                let total = |offset: f32| -> f32 {
                    (-10..=10).map(|x| {
                        retrace((x as f32 - offset).powi(2), radius, 0.88, passes)
                    }).sum()
                };
                for offset in [0.23, 0.5, 0.96] {
                    assert!((total(offset) - total(0.)).abs() < 0.001 * radius);
                }
                assert!(total(0.) < 2. * radius);
            }
        }
    }

    #[test]
    fn thin_lift_integrates_to_the_same_amount_between_pixel_centres() {
        for radius in [0.15_f32, 0.5, 0.9, 1.4, 3.8] {
            for offset in [0., 0.23, 0.5, 0.96] {
                let total: f32 = (-6..7)
                    .map(|x| contact((x as f32 - offset).powi(2), radius))
                    .sum();
                assert!((total - 48. / 35. * radius).abs() < 0.00001);
            }
        }
    }
}
