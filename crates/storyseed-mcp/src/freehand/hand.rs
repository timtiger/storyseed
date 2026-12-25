//! Coherent variations between graphite waypoints, baked into editable samples.
use super::{gesture, sample_steps, Point, Stroke};

struct Motion(u32);

impl Motion {
    // Mix adjacent seeds and copy indices before taking a signed sample.
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9);
        let mut x = self.0;
        x = (x ^ (x >> 16)).wrapping_mul(0x7feb_352d);
        x = (x ^ (x >> 15)).wrapping_mul(0x846c_a68b);
        ((x ^ (x >> 16)) >> 8) as f32 / 8388608. - 1.
    }

    // A pass runs from one pinned point to the next. Intervening knots
    // guide the base curve but never restart the pressure or motion.
    fn pass(&mut self, points: &mut [Point], size: [f32; 2], amount: f32, auto: bool) {
        let distances = gesture::arc_lengths(points);
        let length = distances[points.len() - 1];
        if length < 0.001 {
            return;
        }
        let base = points.to_vec();
        let reach = (0.032 * length).min(0.012 * size[0].min(size[1]));
        let span = 0.035 * length;
        let bow = self.next();
        let sweep = self.next();
        let drift = self.next();
        let load = self.next();
        let timing = self.next();
        let last = points.len() - 1;
        for i in 1..last {
            let s = distances[i];
            let t = s / length;
            let u = 2. * t - 1.;
            let envelope = amount * (1. - u * u).powi(2);
            // The chord gives a smoothed normal, shrinking automatically on
            // a tight reversal where a unit normal would flip direction.
            let [ax, ay] = gesture::at(&base, &distances, s - span);
            let [bx, by] = gesture::at(&base, &distances, s + span);
            let wave = (std::f32::consts::TAU * t).sin();
            let offset =
                envelope * reach * (bow + sweep * wave + 0.24 * drift * (2. * wave * wave - 1.));
            let p = &mut points[i];
            p.x = (p.x - offset * (by - ay) / (2. * span)).clamp(0., size[0]);
            p.y = (p.y + offset * (bx - ax) / (2. * span)).clamp(0., size[1]);
            if auto {
                let gain = 1. + envelope * (0.18 * load + 0.27 * timing * wave);
                p.pressure = (p.pressure * gain).clamp(0., 1.);
            }
        }
    }
}

impl Stroke {
    pub(super) fn vary_hand(
        &self,
        path: &mut [Point],
        scale: [f32; 2],
        limit: [f32; 2],
        copy: u32,
    ) {
        let amount = self.hand.or(self.flow).unwrap_or_default();
        if amount == 0. {
            return;
        }
        let size = [limit[0] * scale[0], limit[1] * scale[1]];
        // Use page-relative coordinates, independent of order and canvas history.
        let seed = self.seed.unwrap_or_else(|| {
            // Adding guides to a flowing line must not change its seed.
            let ends = [self.points[0], *self.points.last().unwrap()];
            let keys = if self.flow.is_some() {
                &ends[..]
            } else {
                &self.points[..]
            };
            keys.iter().fold(0_u32, |mut h, p| {
                for k in 0..2 {
                    let v = (p[k] / limit[k] * 10000.).round() as u32;
                    h = h.wrapping_mul(16777619) ^ v;
                }
                h
            })
        });
        let mut motion = Motion(seed ^ copy.wrapping_mul(0x85eb_ca6b));
        let pixels = |[x, y]: [f32; 2]| [x * scale[0], y * scale[1]];
        if self.flow.is_some() {
            let mut pinned = vec![false; self.points.len()];
            for &k in &self.corners {
                pinned[k - 1] = true;
            }
            let (mut start, mut end) = (0, 0);
            for (i, pair) in self.points.windows(2).enumerate() {
                end += sample_steps(pixels(pair[0]), pixels(pair[1]));
                if pinned[i + 1] || end == path.len() - 1 {
                    motion.pass(
                        &mut path[start..=end],
                        size,
                        amount,
                        self.pressure.is_none(),
                    );
                    start = end;
                }
            }
            return;
        }
        let weight = amount * 0.22 * motion.next();
        let timing = amount * 0.47 * motion.next();
        let mut start = 0;
        for pair in self.points.windows(2) {
            // Repeat placement may have scaled the line. The sample count
            // still belongs to the original, untransformed segment.
            let steps = sample_steps(pixels(pair[0]), pixels(pair[1]));
            let end = start + steps;
            let dx = path[end].x - path[start].x;
            let dy = path[end].y - path[start].y;
            let length = dx.hypot(dy);
            let travel = length.min(size[0].min(size[1]) * 0.26);
            let bend = 0.049 * motion.next();
            let sweep = 0.043 * motion.next();
            let load = 0.21 * motion.next();
            // Ease displacement and its derivative to zero at both knots.
            // A broad bow and a smaller counter-curve avoid per-pixel jitter.
            for (i, p) in path[start + 1..end].iter_mut().enumerate() {
                let t = (i + 1) as f32 / steps as f32;
                let u = 2. * t - 1.;
                let envelope = amount * (1. - u * u).powi(2);
                let shift = envelope * (bend + sweep * u) * travel / length.max(0.001);
                p.x = (p.x - dy * shift).clamp(0., size[0]);
                p.y = (p.y + dx * shift).clamp(0., size[1]);
                let change = envelope * (load + timing * 2. * u);
                p.pressure = (p.pressure * (1. + change)).clamp(0., 1.);
            }
            start = end;
        }
        debug_assert_eq!(start + 1, path.len());
        // Only automatic pressure gets a different overall weight per pass.
        if self.pressure.is_none() {
            for p in path {
                p.pressure = (p.pressure * (1. + weight)).clamp(0., 1.);
            }
        }
    }
}
#[cfg(test)]
mod tests {

    use crate::freehand::CurvesArgs;
    use storyseed_core::{Canvas, DrawCommand};
    use serde_json::{json, Value};

    fn paint(stroke: Value) -> Vec<Vec<[f32; 3]>> {
        let mut args: CurvesArgs = serde_json::from_value(json!({
            "composition_id":"test","units":"px","strokes":[stroke],"preview_only":true
        }))
        .unwrap();
        let mut canvas = Canvas::new(400, 200, 72, None).unwrap();
        let preview = args.run(&mut canvas).unwrap();
        assert_eq!(canvas.command_count(), 0);
        args.preview_only = false;
        assert_eq!(
            args.run(&mut canvas).unwrap()["strokes"],
            preview["strokes"]
        );
        canvas
            .command_history()
            .iter()
            .map(|cmd| {
                let DrawCommand::Graphite { points, .. } = cmd else {
                    panic!()
                };
                points.iter().map(|p| [p.x, p.y, p.pressure]).collect()
            })
            .collect()
    }

    #[test]
    fn knots_pressure_and_lift_survive_a_return_pass() {
        let mut s = json!({"brush":"graphite","points":[[10,90],[130,90],[10,90],[10,150]],
            "corners":[2,3],"pressure":[0.2,0.8,0.,0.],"hand":1.});
        let varied = paint(s.clone());
        s["hand"] = json!(0);
        let original = paint(s.clone());
        s.as_object_mut().unwrap().remove("hand");
        assert_eq!(original, paint(s));
        for i in [0, 40, 80, 100] {
            assert_eq!(varied[0][i], original[0][i]);
        }
        assert_ne!(varied[0][20][1], varied[0][60][1]);
        assert_ne!(varied[0][20][2], original[0][20][2]);
        assert!(varied[0][80..].iter().all(|p| p[2] == 0.));
    }

    #[test]
    fn each_copy_has_its_own_replayable_motion() {
        let mut s = json!({"brush":"graphite","points":[[40,40],[352,40]],"touch":"gesture",
            "hand":0.9,"seed":17,"repeat":{"count":3,"step":[0,50]}});
        let a = paint(s.clone());
        assert_eq!(a, paint(s.clone()));
        for (i, path) in a.iter().enumerate() {
            let y = 40. + i as f32 * 50.;
            assert_eq!(path[0], [40., y, 0.]);
            assert_eq!(path.last().unwrap(), &[352., y, 0.]);
            assert!(path
                .iter()
                .all(|p| (p[1] - y).abs() < 6. && (0.0..=1.).contains(&p[2])));
        }
        assert_ne!(a[0][52][1], a[1][52][1] - 50.);
        assert_ne!(a[0][52][2], a[1][52][2]);
        s.as_object_mut().unwrap().remove("repeat");
        assert_eq!(a[0], paint(s.clone())[0]);
        s["seed"] = json!(19);
        assert_ne!(a[0], paint(s)[0]);
    }

    #[test]
    fn stays_on_page_with_scaled_repeats_and_short_segments() {
        let paths = paint(
            json!({"brush":"graphite","points":[[0,0],[0.001,0],[180,0],[182,1]],
            "hand":1.,"repeat":{"count":5,"step":[0,31],"variation":0.6,"seed":123}}),
        );
        for p in paths.iter().flatten() {
            assert!((0.0..=400.).contains(&p[0]) && (0.0..=200.).contains(&p[1]));
        }
    }

    #[test]
    fn flow_is_independent_of_redundant_waypoints_and_preserves_ends() {
        let mut s = json!({"brush":"graphite","flow":0.9,"points":[[50,100],[350,100]]});
        let sparse = paint(s.clone());
        s["points"] = json!([[50, 100], [110, 100], [200, 100], [260, 100], [350, 100]]);
        let dense = paint(s.clone());
        // Unequal guide intervals change the cubic interpolator's sample
        // spacing. Compare at equal travel, not equal sample indices.
        for &[x, y, pressure] in &dense[0] {
            let j = sparse[0]
                .partition_point(|p| p[0] < x)
                .clamp(1, sparse[0].len() - 1);
            let (a, b) = (sparse[0][j - 1], sparse[0][j]);
            let t = (x - a[0]) / (b[0] - a[0]);
            assert!((y - (a[1] + t * (b[1] - a[1]))).abs() < 0.003);
            assert!((pressure - (a[2] + t * (b[2] - a[2]))).abs() < 0.001);
        }
        assert_eq!(dense[0][0], [50., 100., 0.62]);
        assert_eq!(dense[0][100], [350., 100., 0.62]);
        assert!((dense[0][50][1] - 100.).abs() > 0.01);
        assert!((dense[0][50][2] - 0.62).abs() > 0.001);
        s["flow"] = json!(0.);
        let disabled = paint(s.clone());
        s.as_object_mut().unwrap().remove("flow");
        assert_eq!(disabled, paint(s));
    }

    #[test]
    fn flow_keeps_explicit_pressure_and_named_corners_on_scaled_copies() {
        let mut s = json!({"brush":"graphite","flow":0.95,"seed":4,
            "points":[[80,60],[140,60],[200,60],[200,90],[260,90]],
            "corners":[4,3],"pressure":[0.,0.7,0.,0.,1.],
            "repeat":{"count":3,"step":[0,34],"variation":0.3,"seed":29}});
        let actual = paint(s.clone());
        assert_eq!(actual, paint(s.clone()));
        s["flow"] = json!(0.);
        let base = paint(s);
        for (a, b) in actual.iter().zip(base) {
            for k in [0, 40, 52, 72] {
                assert_eq!(a[k], b[k]);
            }
            assert_ne!(a[20], b[20]);
            assert!(a.iter().zip(b).all(|(p, q)| p[2] == q[2]));
        }
    }

    #[test]
    fn flow_retraces_and_lifts_without_leaving_paper() {
        for touch in ["gesture", "flick", "taper"] {
            let a = paint(json!({"brush":"graphite","flow":1,"seed":17,"touch":touch,
                "points":[[0,0],[360,0],[0,0],[0,200],[400,200]]}));
            assert_eq!(a[0].last().unwrap(), &[400., 200., 0.]);
            assert!(a[0].iter().all(|p| (0.0..=400.).contains(&p[0])
                && (0.0..=200.).contains(&p[1])
                && (0.0..=1.).contains(&p[2])));
        }
    }

    #[test]
    fn flowing_copies_have_distinct_replayable_motion() {
        let mut s = json!({"brush":"graphite","flow":1,"seed":3,"points":[[20,50],[380,50]],
            "repeat":{"count":2,"step":[0,100]}});
        let a = paint(s.clone());
        assert_eq!(a, paint(s.clone()));
        assert_ne!(a[0][60][2], a[1][60][2]);
        s["seed"] = json!(9);
        assert_ne!(a, paint(s));
    }

    #[test]
    fn invalid_motion_rejects_the_group() {
        for fields in [
            json!({"flow":1.01}),
            json!({"flow":-0.1}),
            json!({"hand":0.5,"flow":0.5}),
            json!({"flow":1,"brush":"pen"}),
            json!({"flow":1,"closed":true}),
            json!({"flow":1,"touch":"classic"}),
            json!({"hand":1.01}),
            json!({"hand":-0.1}),
            json!({"hand":1,"brush":"pen"}),
            json!({"hand":1,"closed":true}),
            json!({"hand":1,"touch":"classic"}),
            json!({"seed":1}),
        ] {
            let mut s = json!({"brush":"graphite","points":[[10,10],[40,50],[80,30]]});
            s.as_object_mut()
                .unwrap()
                .extend(fields.as_object().unwrap().clone());
            let args: CurvesArgs = serde_json::from_value(json!({"composition_id":"test",
                "strokes":[{"points":[[5,5],[30,80]]},s]}))
            .unwrap();
            let mut c = Canvas::new(100, 100, 72, None).unwrap();
            assert!(args.run(&mut c).is_err());
            assert_eq!(c.command_count(), 0);
        }
    }
}
