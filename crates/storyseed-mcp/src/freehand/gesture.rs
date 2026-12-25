//! A light entry, early press and long release, with extra weight at turns.
//! Only pressure changes. The existing path remains editable and replayable.
use super::Point;

fn ease(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}

pub(super) fn at(path: &[Point], distances: &[f32], s: f32) -> [f32; 2] {
    let i = distances.partition_point(|&d| d < s);
    if i == 0 {
        return [path[0].x, path[0].y];
    }
    if i == path.len() {
        let p = path[i - 1];
        return [p.x, p.y];
    }
    let t = (s - distances[i - 1]) / (distances[i] - distances[i - 1]);
    let (a, b) = (path[i - 1], path[i]);
    [a.x + t * (b.x - a.x), a.y + t * (b.y - a.y)]
}

// Compare the two chords around a point. Looking over a fraction of
// the travelled distance keeps the accent independent of knot density.
fn bend(path: &[Point], distances: &[f32], s: f32, span: f32) -> f32 {
    let [x, y] = at(path, distances, s);
    let [ax, ay] = at(path, distances, s - span);
    let [bx, by] = at(path, distances, s + span);
    let (ux, uy, vx, vy) = (x - ax, y - ay, bx - x, by - y);
    let norm = ux.hypot(uy) * vx.hypot(vy);
    if norm <= 0. {
        return 0.;
    }
    let cos = ((ux * vx + uy * vy) / norm).clamp(-1., 1.);
    (2. * (1. - cos)).min(1.)
}

pub(super) fn arc_lengths(path: &[Point]) -> Vec<f32> {
    let mut distances = Vec::with_capacity(path.len());
    let mut total = 0.;
    distances.push(total);
    for segment in path.windows(2) {
        total += (segment[1].x - segment[0].x).hypot(segment[1].y - segment[0].y);
        distances.push(total);
    }
    distances
}

pub(super) fn shape(path: &mut [Point]) {
    let distances = arc_lengths(path);
    let total = *distances.last().unwrap();
    if total <= 0. {
        return;
    }

    // Smooth the turn response on a common arc-length grid. An exact
    // corner otherwise produces a needle-like pressure spike.
    let turns: [f32; 65] =
        std::array::from_fn(|i| bend(path, &distances, total * i as f32 / 64., total * 0.09));
    let accent: [f32; 65] = std::array::from_fn(|i| {
        let weights = [1., 2., 3., 4., 3., 2., 1.];
        weights
            .iter()
            .enumerate()
            .map(|(j, w)| w * turns[(i + j).saturating_sub(3).min(64)])
            .sum::<f32>()
            / 16.
    });
    // A short loaded section followed by a longer lift. Start gently:
    // pressure also enlarges the contact footprint of a pointed lead.
    const PEAK: f32 = 0.38;
    for (p, s) in path.iter_mut().zip(distances) {
        let t = s / total;
        let k = ((t * 64.) as usize).min(63);
        let f = t * 64. - k as f32;
        let turn = accent[k] * (1. - f) + accent[k + 1] * f;
        let envelope = if t < PEAK {
            let entry = ease(t / PEAK);
            entry * (0.45 + 0.55 * entry)
        } else {
            ease((1. - t) / (1. - PEAK))
        };
        p.pressure = (envelope * (0.76 + 0.24 * turn)).clamp(0., 1.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line() -> Vec<Point> {
        (0..=100).map(|i| Point::new(i as f32, 0., 1.)).collect()
    }

    #[test]
    fn enters_lightly_and_lifts_over_a_longer_distance() {
        let mut path = line();
        shape(&mut path);
        assert_eq!(path[0].pressure, 0.);
        assert_eq!(path[100].pressure, 0.);
        assert!(path[..=38]
            .windows(2)
            .all(|p| p[0].pressure <= p[1].pressure));
        assert!(path[38..]
            .windows(2)
            .all(|p| p[0].pressure >= p[1].pressure));
        assert!((path[38].pressure - 0.76).abs() < 0.0001);
        // The tip departs more gradually than it lands. At equal distances
        // from the ends the departing lead should have less weight.
        assert!(path[90].pressure < path[10].pressure);
        assert!(path[10].pressure < 0.10);
    }

    #[test]
    fn corner_adds_weight_locally_without_moving_the_line() {
        let mut plain = line();
        let mut elbow = line();
        for p in &mut elbow[51..] {
            p.y = p.x - 50.;
            p.x = 50.;
        }
        let old = elbow.clone();
        shape(&mut plain);
        shape(&mut elbow);
        for (a, b) in old.iter().zip(&elbow) {
            assert_eq!((a.x, a.y), (b.x, b.y));
            assert!((0.0..=1.).contains(&b.pressure));
        }
        assert!(elbow[50].pressure - plain[50].pressure > 0.15);
        assert_eq!(elbow[20].pressure, plain[20].pressure);
        assert_eq!(elbow[80].pressure, plain[80].pressure);
    }

    #[test]
    fn sampling_is_independent_of_scale_orientation_and_repeated_points() {
        let mut dense = line();
        shape(&mut dense);
        let indices = [0, 1, 11, 38, 38, 46, 95, 100];
        let mut sparse = indices.map(|i| Point::new(5., 400. - 4. * i as f32, 1.));
        shape(&mut sparse);
        for (p, i) in sparse.iter().zip(indices) {
            assert!((p.pressure - dense[i].pressure).abs() < 0.0001);
        }
    }
}
