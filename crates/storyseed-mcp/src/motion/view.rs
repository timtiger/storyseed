//! Canvas-space lighting and a continuous camera. Sampled directly at the
//! requested frame, so seek and export do not depend on previous frames.
use super::{ease, Timeline};
use anyhow::{ensure, Result};
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Camera {
    /// Magnification at first and last frame. Each in 1.0–1.6.
    from: f32,
    to: f32,
    /// Stationary point in canvas percentages.
    anchor: [f32; 2],
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Light {
    /// Lamp center in canvas percentages. The light sits behind actors.
    at: [f32; 2],
    /// Glow radius as a percent of canvas height, 0.5 to 35.
    radius: f32,
    pub(super) start: u32,
    /// First unlit frame.
    pub(super) end: u32,
    /// Number of frames to fade at either end. Zero for a hard switch.
    #[serde(default)]
    pub(super) fade: u32,
}

fn point(p: [f32; 2]) -> bool {
    p.iter().all(|n| (0.0..=100.).contains(n))
}

impl Timeline {
    pub(super) fn check_view(&self) -> Result<()> {
        if let Some(cam) = &self.camera {
            ensure!(
                point(cam.anchor) && [cam.from, cam.to].iter().all(|v| (1.0..=1.6).contains(v)),
                "camera requires a canvas anchor and zoom 1–1.6"
            );
        }
        ensure!(self.lights.len() <= 12, "use at most 12 light cues");
        for light in &self.lights {
            ensure!(
                point(light.at)
                    && (0.5..=35.).contains(&light.radius)
                    && light.start < light.end
                    && light.end <= self.frames
                    && light.fade <= (light.end - light.start) / 2,
                "invalid light position, radius, interval or fade"
            );
        }
        Ok(())
    }

    pub(super) fn illuminate(&self, frame: u32, pixels: &mut [u8], w: u32, h: u32) {
        for l in &self.lights {
            if !(l.start..l.end).contains(&frame) {
                continue;
            }
            let strength = if l.fade == 0 {
                1.
            } else {
                ease(((frame - l.start + 1).min(l.end - frame) as f32 / l.fade as f32).min(1.))
            };
            let cx = l.at[0] * w as f32 / 100.;
            let cy = l.at[1] * h as f32 / 100.;
            let radius = l.radius * h as f32 / 100.;
            for y in (cy - radius) as u32..((cy + radius).ceil() as u32).min(h) {
                let dy = (y as f32 + 0.5 - cy) / radius;
                for x in (cx - radius) as u32..((cx + radius).ceil() as u32).min(w) {
                    let dx = (x as f32 + 0.5 - cx) / radius;
                    let d = (dx * dx + dy * dy).sqrt();
                    if d >= 1. {
                        continue;
                    }
                    let core = 1. - ease(((d - 0.06) / 0.11).clamp(0., 1.));
                    let glow = (1. - d).powi(3);
                    let i = ((y * w + x) * 4) as usize;
                    for (c, light) in pixels[i..i + 3].iter_mut().zip([1., 0.65, 0.21]) {
                        let amount = strength * (core + (1. - core) * glow * light * 0.87);
                        *c = (f32::from(*c) + (255. - f32::from(*c)) * amount).round() as u8;
                    }
                }
            }
        }
    }

    pub(super) fn project(
        &self,
        frame: u32,
        pixels: &mut Vec<u8>,
        anchors: &mut Value,
        w: u32,
        h: u32,
    ) {
        let Some(cam) = &self.camera else { return };
        let time = frame as f32 / self.frames.saturating_sub(1).max(1) as f32;
        let scale = cam.from + (cam.to - cam.from) * ease(time);
        if scale == 1. {
            return;
        }
        let center = [
            cam.anchor[0] * w as f32 / 100.,
            cam.anchor[1] * h as f32 / 100.,
        ];
        if let Some(actors) = anchors.as_object_mut() {
            for joints in actors.values_mut().filter_map(Value::as_object_mut) {
                for pair in joints.values_mut().filter_map(Value::as_array_mut) {
                    for (value, origin) in pair.iter_mut().zip(center) {
                        if let Some(v) = value.as_f64() {
                            *value = Value::from(origin + (v as f32 - origin) * scale);
                        }
                    }
                }
            }
        }
        // Pixel centers stay continuous throughout the move. An integer crop
        // before resizing produces visible jumps on slow, small pushes.
        let axis = |coord: u32, origin: f32, len: u32| {
            let p =
                (origin + (coord as f32 + 0.5 - origin) / scale - 0.5).clamp(0., (len - 1) as f32);
            let a = p as usize;
            (
                a,
                (a + 1).min(len as usize - 1),
                ((p - a as f32) * 256.).round() as u32,
            )
        };
        let cols: Vec<_> = (0..w).map(|x| axis(x, center[0], w)).collect();
        let mut dst = vec![255; pixels.len()];
        let stride = w as usize * 4;
        for (y, row) in dst.chunks_exact_mut(stride).enumerate() {
            let (top, bottom, fy) = axis(y as u32, center[1], h);
            let a = &pixels[top * stride..(top + 1) * stride];
            let b = &pixels[bottom * stride..(bottom + 1) * stride];
            for (pixel, &(left, right, fx)) in row.chunks_exact_mut(4).zip(&cols) {
                for (k, out) in pixel[..3].iter_mut().enumerate() {
                    let blend = |line: &[u8]| {
                        u32::from(line[left * 4 + k]) * (256 - fx)
                            + u32::from(line[right * 4 + k]) * fx
                    };
                    *out = ((blend(a) * (256 - fy) + blend(b) * fy + 32768) >> 16) as u8;
                }
            }
        }
        *pixels = dst;
    }
}
