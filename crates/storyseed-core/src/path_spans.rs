//! Even-odd fill at pixel centers, with intersections shared across each row.

pub(super) fn for_each_span(
    points: &[(f32, f32)],
    width: u32,
    height: u32,
    mut paint: impl FnMut(u32, std::ops::Range<u32>),
) {
    if points.len() < 3 || width == 0 || height == 0 {
        return;
    }
    let (low, high) = points
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), &(_, y)| {
            (lo.min(y), hi.max(y))
        });
    let mut crossings = Vec::new();
    for y in (low as u32)..(high.ceil() as u32).min(height) {
        crossings.clear();
        let py = y as f32 + 0.5;
        let (mut xj, mut yj) = points[points.len() - 1];
        for &(xi, yi) in points {
            // Keep the edge direction and arithmetic of point_in_polygon. Reversing
            // endpoints can round differently on a boundary through a pixel center.
            if (yi > py) != (yj > py) {
                let x = (xj - xi) * (py - yi) / (yj - yi) + xi;
                if !x.is_nan() {
                    // A ray crosses when px + 0.5 < x. Clip only after computing
                    // the intersection so edges outside the canvas still pair up.
                    crossings.push(((x - 0.5).ceil() as u32).min(width));
                }
            }
            (xj, yj) = (xi, yi);
        }
        crossings.sort_unstable();
        let mut pairs = crossings.rchunks_exact(2);
        for pair in &mut pairs {
            if pair[0] < pair[1] {
                paint(y, pair[0]..pair[1]);
            }
        }
        // If an overflowing intersection evaluated to NaN, the reference
        // comparison ignored it. Match its rightward ray even for odd counts.
        if let &[end] = pairs.remainder() {
            paint(y, 0..end);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::point_in_polygon;

    fn compare(points: &[(f32, f32)]) {
        let mut painted = [[false; 17]; 13];
        for_each_span(points, 17, 13, |y, span| {
            for x in span {
                let pixel = &mut painted[y as usize][x as usize];
                assert!(!*pixel, "overlap at {x},{y}");
                *pixel = true;
            }
        });
        for (y, row) in painted.iter().enumerate() {
            for (x, &marked) in row.iter().enumerate() {
                assert_eq!(
                    marked,
                    point_in_polygon(x as f32 + 0.5, y as f32 + 0.5, points),
                    "at {x},{y} for {points:?}"
                );
            }
        }
    }

    #[test]
    fn clipped_edges_half_pixels_and_self_intersections() {
        compare(&[]);
        compare(&[(1., 1.), (12., 7.)]);
        compare(&[(-2., 2.), (-1., 6.), (-3., 11.)]);
        compare(&[(0.5, 1.5), (8.5, 1.5), (8.5, 7.5), (0.5, 7.5), (0.5, 1.5)]);
        compare(&[(-4., -1.), (20., 14.), (-4., 14.), (20., -1.)]);
        compare(&[(0., 0.), (20., 0.), (20., 8.), (7., 3.), (0., 9.)]);
    }

    #[test]
    fn generated_contours_match_pixel_reference() {
        let mut seed = 7u32;
        let mut coord = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 16) as f32 / 2048.0 - 8.0
        };
        for count in 3..80 {
            let points: Vec<_> = (0..count).map(|_| (coord(), coord())).collect();
            compare(&points);
        }
    }
}
