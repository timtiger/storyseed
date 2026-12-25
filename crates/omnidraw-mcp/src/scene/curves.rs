use super::{dot, shade, Camera, DrawCommand, Item, Point, Shape, V, XY};
use std::f64::consts::TAU;

const SEGMENTS: usize = 96;

fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(v: V) -> V {
    let length = dot(v, v).sqrt();
    v.map(|a| a / length)
}

impl Item {
    pub(super) fn samples(&self, camera: &Camera) -> Vec<V> {
        let [x, y, z] = self.center;
        let [rx, ry, rz] = self.size.map(|s| s / 2.);
        let angles = (0..SEGMENTS).map(|n| (TAU * n as f64 / SEGMENTS as f64).sin_cos());
        match self.shape {
            Shape::Triangle => vec![[x - rx, y - ry, z], [x + rx, y - ry, z], [x, y + ry, z]],
            Shape::Sphere => {
                // In unit-sphere coordinates tangent points q satisfy eye·q = 1.
                // The circle cut out by that plane is the perspective silhouette.
                let eye = camera.eye();
                let e: V = std::array::from_fn(|k| (eye[k] - self.center[k]) / (self.size[k] / 2.));
                let inv = 1. / dot(e, e);
                let radius = (1. - inv).sqrt();
                let axis = unit(e);
                let u = unit(cross(
                    axis,
                    if axis[1].abs() < 0.9 {
                        [0., 1., 0.]
                    } else {
                        [1., 0., 0.]
                    },
                ));
                let v = cross(axis, u);
                angles
                    .map(|(sin, cos)| {
                        std::array::from_fn(|k| {
                            let q = e[k] * inv + radius * (cos * u[k] + sin * v[k]);
                            self.center[k] + self.size[k] * 0.5 * q
                        })
                    })
                    .collect()
            }
            Shape::Cylinder | Shape::Cone => {
                let top = if self.shape == Shape::Cone { 0. } else { 1. };
                angles
                    .flat_map(|(sin, cos)| {
                        [
                            [x + rx * cos, y - ry, z + rz * sin],
                            [x + top * rx * cos, y + ry, z + top * rz * sin],
                        ]
                    })
                    .collect()
            }
            _ => (0..8).map(|n| self.point(n)).collect(),
        }
    }

    pub(super) fn paint_round(&self, points: &[XY], commands: &mut Vec<DrawCommand>) {
        let mut face = |vertices: Vec<XY>, tone: f64| {
            commands.push(DrawCommand::FillPath {
                vertices: vertices
                    .into_iter()
                    .map(|[x, y]| Point::new(x as f32, y as f32, 1.))
                    .collect(),
                color: shade(self.color, tone),
                opacity: 1.,
            });
        };
        if self.shape == Shape::Sphere {
            // Nested contours keep the shading inside the projected silhouette.
            let mean: XY = std::array::from_fn(|k| {
                points.iter().map(|p| p[k]).sum::<f64>() / points.len() as f64
            });
            let light = points
                .iter()
                .min_by(|a, b| (a[0] + a[1]).total_cmp(&(b[0] + b[1])))
                .unwrap();
            let focus: XY = std::array::from_fn(|k| mean[k] * 0.48 + light[k] * 0.52);
            for n in 0..24 {
                let t = n as f64 / 24.;
                face(
                    points
                        .iter()
                        .map(|p| std::array::from_fn(|k| p[k] + (focus[k] - p[k]) * t))
                        .collect(),
                    0.54 + 0.72 * (1. - (1. - t).powi(2)).sqrt(),
                );
            }
            return;
        }
        // Each pair gives the bottom and top of one generator. Back faces
        // wind clockwise in world coordinates, reversed by the screen Y axis.
        for i in 0..SEGMENTS {
            let j = (i + 1) % SEGMENTS;
            let [a, b, c, d] = [
                points[2 * i],
                points[2 * j],
                points[2 * j + 1],
                points[2 * i + 1],
            ];
            let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            if area <= 0. {
                continue;
            }
            let angle = TAU * (i as f64 + 0.5) / SEGMENTS as f64;
            let tone = 0.64 + 0.48 * (0.85 * angle.sin() - 0.53 * angle.cos()).max(0.);
            if self.shape == Shape::Cone {
                face(vec![a, b, c], tone);
            } else {
                face(vec![a, b, c, d], tone);
            }
        }
        if self.shape == Shape::Cylinder {
            face(points.iter().skip(1).step_by(2).copied().collect(), 1.22);
        }
    }
}
