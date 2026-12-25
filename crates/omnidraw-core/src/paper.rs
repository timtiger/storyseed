use super::{deterministic_hash_2d, lerp};

fn sample(x: u32, y: u32) -> f32 {
    (deterministic_hash_2d(x, y) >> 8) as f32 / 8_388_608. - 1.
}

pub(super) fn ease(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}

// Smooth value noise. Paper is fixed in page coordinates, independently of
// stroke order. Coordinates must be non-negative.
pub(super) fn noise(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor() as u32, y.floor() as u32);
    let (u, v) = (ease(x.fract()), ease(y.fract()));
    lerp(
        lerp(sample(ix, iy), sample(ix + 1, iy), u),
        lerp(sample(ix, iy + 1), sample(ix + 1, iy + 1), u),
        v,
    )
}
