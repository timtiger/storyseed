//! Inspect and revise freehand commands without flattening the scene.
use super::{parse_hex_rgb, scale_draw_command, Canvas, DrawCommand, SceneState};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::collections::BTreeMap;
use std::ops::Range;

#[derive(Debug, Serialize)]
pub struct Measurement {
    /// Base paint by command, independent of opacity, lighting and occlusion.
    pub base_colors: BTreeMap<String, usize>,
    pub base_color_count: usize,
    /// Pixel edges, right and bottom exclusive.
    pub bounds_px: Option<[u32; 4]>,
    pub visible_bounds_px: Option<[u32; 4]>,
    pub painted_pixels: usize,
    pub visible_pixels: usize,
    /// Four-connected perimeter, including holes.
    pub perimeter_px: usize,
    pub touches_edge: bool,
    pub layer_opacity: f32,
    /// Fraction of alpha mass blocked by later strokes and upper layers.
    pub covered_percent: f64,
}

#[derive(Default)]
pub struct Correction {
    /// Desired center in page pixels.
    pub center: Option<[f32; 2]>,
    /// Fit inside a pixel box while preserving proportions.
    pub target: Option<[f32; 4]>,
    pub front: bool,
    pub auto_place: bool,
}

pub struct Review<R = Range<usize>> {
    pub before: Measurement,
    pub after: Option<Measurement>,
    pub range: R,
}

type SelectionReview = Review<Vec<Range<usize>>>;

fn base_color(c: &DrawCommand) -> Option<&str> {
    match c {
        DrawCommand::CurveStroke { brush, .. } => Some(&brush.color),
        DrawCommand::Fur { color, .. }
        | DrawCommand::Graphite { color, .. }
        | DrawCommand::Watercolor { color, .. }
        | DrawCommand::FillPath { color, .. }
        | DrawCommand::SmoothFill { color, .. }
        | DrawCommand::LitFill { color, .. } => Some(color),
        _ => None,
    }
}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

fn edit_rgb(value: &str) -> Result<[u8; 3]> {
    let digits = value.strip_prefix('#').unwrap_or(value);
    ensure!(
        matches!(digits.len(), 3 | 6) && digits.bytes().all(|b| b.is_ascii_hexdigit()),
        "use a hex color such as #3865D2"
    );
    parse_hex_rgb(digits)
}

fn extend(rect: &mut Option<[u32; 4]>, x: u32, y: u32) {
    let r = rect.get_or_insert([x, y, x + 1, y + 1]);
    r[0] = r[0].min(x);
    r[1] = r[1].min(y);
    r[2] = r[2].max(x + 1);
    r[3] = r[3].max(y + 1);
}

// Slide a window the size of the selection across the foreground. Column
// counts make an exhaustive search linear in page pixels with one row of memory.
fn nearest_gap(
    w: usize,
    h: usize,
    [l, t, r, b]: [u32; 4],
    edge_bleed: usize,
    blocked: impl Fn(usize) -> bool,
) -> Option<[f32; 2]> {
    let pad = (w.min(h) / 40).max(1);
    let left_pad = pad + usize::from(l == 0) * edge_bleed;
    let top_pad = pad + usize::from(t == 0) * edge_bleed;
    let width = (r - l) as usize + left_pad + pad + usize::from(r as usize == w) * edge_bleed;
    let height = (b - t) as usize + top_pad + pad + usize::from(b as usize == h) * edge_bleed;
    if width > w || height > h {
        return None;
    }
    let mut columns = vec![0usize; w];
    let mut best = None;
    let mut cost = i64::MAX;
    for y in 0..h {
        let mut count = 0;
        for x in 0..w {
            columns[x] += usize::from(blocked(y * w + x));
            if y >= height {
                columns[x] -= usize::from(blocked((y - height) * w + x));
            }
            count += columns[x];
            if x >= width {
                count -= columns[x - width];
            }
            if count != 0 || x + 1 < width || y + 1 < height {
                continue;
            }
            let left = x + 1 - width + left_pad;
            let top = y + 1 - height + top_pad;
            let distance = (left as i64 - l as i64).pow(2) + (top as i64 - t as i64).pow(2);
            if distance < cost {
                cost = distance;
                best = Some([
                    left as f32 + (r - l) as f32 * 0.5,
                    top as f32 + (b - t) as f32 * 0.5,
                ]);
            }
        }
    }
    best
}

impl Canvas {
    pub fn command_count(&self) -> usize {
        self.scene.commands.len()
    }

    pub fn object_ranges(&self, id: &str) -> Vec<Range<usize>> {
        let mut ranges: Vec<Range<usize>> = Vec::new();
        for (&i, name) in &self.scene.object_ids {
            if name != id {
                continue;
            }
            match ranges.last_mut() {
                Some(last) if last.end == i => last.end += 1,
                _ => ranges.push(i..i + 1),
            }
        }
        ranges
    }

    // Clear only the measured alpha between ranges. A later hard lead may
    // press graphite left by the selected strokes into the paper.
    fn coverage_mask(&mut self, commands: &[DrawCommand]) -> Result<Vec<u8>> {
        self.active_layer_mut()?.pixels.fill(0);
        for c in commands {
            self.execute_command(c, false)?;
        }
        Ok(self
            .active_layer_mut()?
            .pixels
            .chunks_exact(4)
            .map(|p| p[3])
            .collect())
    }

    /// Range is zero-based, end exclusive. A layer change or effect in the
    /// suffix would invalidate the independent masks, so reject it explicitly.
    fn measure_paint(
        &self,
        ranges: &[Range<usize>],
        auto_place: bool,
    ) -> Result<(Measurement, Option<[f32; 2]>)> {
        let commands = &self.scene.commands;
        ensure!(
            !ranges.is_empty()
                && ranges
                    .iter()
                    .all(|r| !r.is_empty() && r.end <= commands.len())
                && ranges.windows(2).all(|pair| pair[0].end <= pair[1].start),
            "choose existing strokes"
        );
        let range = ranges[0].clone();
        ensure!(commands[range.start..].iter().all(|c| base_color(c).is_some()),
            "select draw_curves or draw_figure strokes after the last layer change, effect or other unsupported command");
        let mut counts = BTreeMap::new();
        for i in ranges.iter().cloned().flatten() {
            let rgb = parse_hex_rgb(base_color(&commands[i]).context("unsupported stroke")?)?;
            *counts.entry(rgb).or_insert(0usize) += 1;
        }
        // Bound the response for drawings with many distinct shades.
        let base_color_count = counts.len();
        let mut colors: Vec<_> = counts.into_iter().collect();
        colors.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
        let base_colors = colors
            .into_iter()
            .take(16)
            .map(|(rgb, n)| (hex(rgb), n))
            .collect();
        let layer_index = self
            .layers
            .iter()
            .position(|l| l.name == self.active_layer)
            .ok_or(super::StorySeedError::NoLayers)?;
        let layer = &self.layers[layer_index];
        let mut scratch = Canvas::new(self.width, self.height, self.dpi, None)?;
        scratch.paper_grain = self.paper_grain.clone();
        scratch.paper_grain_intensity = self.paper_grain_intensity;
        let layered = |c: &DrawCommand| matches!(c, DrawCommand::Graphite { tooth: Some(_), .. });
        if commands[range.start..].iter().any(layered)
            && commands[..range.start].iter().any(layered)
        {
            for cmd in &commands[..range.start] {
                scratch.execute_command(cmd, false)?;
            }
        }
        let mut mask = scratch.coverage_mask(&commands[range.clone()])?;
        // Keep the selected silhouette separate from its visible contribution.
        // A gap can hide earlier marks, never the marks drawn after it.
        let mut visible_alpha = None;
        let mut end = range.end;
        for next in &ranges[1..] {
            let visible = visible_alpha
                .get_or_insert_with(|| mask.iter().map(|&a| a as f32).collect::<Vec<_>>());
            let gap = scratch.coverage_mask(&commands[end..next.start])?;
            for (v, a) in visible.iter_mut().zip(gap) {
                *v *= 1. - a as f32 / 255.;
            }
            let ink = scratch.coverage_mask(&commands[next.clone()])?;
            for ((v, m), a) in visible.iter_mut().zip(&mut mask).zip(ink) {
                let keep = 1. - a as f32 / 255.;
                *v = a as f32 + *v * keep;
                *m = (a as f32 + *m as f32 * keep).round() as u8;
                *v = v.min(*m as f32);
            }
            end = next.end;
        }
        let overlay = if end < commands.len() {
            Some(scratch.coverage_mask(&commands[end..])?)
        } else {
            None
        };
        let w = self.width as usize;
        let transmission = |i: usize| {
            let mut value = overlay
                .as_ref()
                .map_or(1., |front| 1. - front[i] as f64 / 255.);
            for upper in &self.layers[layer_index + 1..] {
                if upper.visible {
                    value *= 1. - upper.opacity as f64 * upper.pixels[i * 4 + 3] as f64 / 255.;
                }
            }
            value
        };
        let (mut bounds, mut visible) = (None, None);
        let (mut painted_pixels, mut visible_pixels, mut perimeter_px) = (0, 0, 0);
        let (mut total, mut remaining) = (0., 0.);
        let layer_opacity = if layer.visible { layer.opacity } else { 0. };
        for (i, &alpha) in mask.iter().enumerate() {
            if alpha == 0 {
                continue;
            }
            let (x, y) = ((i % w) as u32, (i / w) as u32);
            painted_pixels += 1;
            extend(&mut bounds, x, y);
            perimeter_px += 4;
            if x > 0 && mask[i - 1] > 0 {
                perimeter_px -= 2;
            }
            if y > 0 && mask[i - w] > 0 {
                perimeter_px -= 2;
            }
            let signal =
                visible_alpha.as_ref().map_or(alpha as f64, |a| a[i] as f64) * transmission(i);
            total += alpha as f64;
            remaining += signal;
            if signal * layer_opacity as f64 >= 0.5 {
                visible_pixels += 1;
                extend(&mut visible, x, y);
            }
        }
        let touches_edge = bounds
            .is_some_and(|[l, t, r, b]| l == 0 || t == 0 || r == self.width || b == self.height);
        let covered_percent = if total == 0. {
            0.
        } else {
            (10000. * (1. - remaining / total)).round() / 100.
        };
        let destination = if auto_place && (touches_edge || remaining < total) {
            ensure!(
                layer.visible && layer.opacity > 0.,
                "show the selected layer first"
            );
            let rect = bounds.ok_or_else(|| anyhow::anyhow!("selection has no paint"))?;
            // When a mark touches the page, its full brush footprint is
            // unknown. Reserve extra space for ink that may reappear on moving.
            let bleed = commands[range]
                .iter()
                .map(|cmd| match cmd {
                    DrawCommand::CurveStroke { brush, .. } => brush.size,
                    DrawCommand::Graphite { radius, .. } => radius + 0.5,
                    DrawCommand::Watercolor { radius, .. } => radius * 2.,
                    DrawCommand::Fur { length, .. } => length * 1.7,
                    _ => 0.,
                })
                .fold(0., f32::max)
                .ceil() as usize;
            Some(
                nearest_gap(
                    w,
                    self.height as usize,
                    rect,
                    bleed.min(w.max(self.height as usize)),
                    |i| transmission(i) < 1.,
                )
                .ok_or_else(|| {
                    anyhow::anyhow!("no clear rectangle with margin, try a smaller target or front")
                })?,
            )
        } else {
            None
        };
        Ok((
            Measurement {
                base_colors,
                base_color_count,
                bounds_px: bounds,
                visible_bounds_px: visible,
                painted_pixels,
                visible_pixels,
                perimeter_px,
                touches_edge,
                layer_opacity,
                covered_percent,
            },
            destination,
        ))
    }

    /// Edit a staged command list. No revision or history changes on preview or error.
    pub fn review_paint(
        &mut self,
        range: Range<usize>,
        edit: Correction,
        apply: bool,
    ) -> Result<Review> {
        let result = self.review_ranges(vec![range], edit, apply)?;
        Ok(Review {
            before: result.before,
            after: result.after,
            range: result.range[0].clone(),
        })
    }

    /// Replace exact base colors in the selected commands, preserving gradient
    /// endpoints, light, texture, opacity, object IDs and command order.
    pub fn recolor_ranges(
        &mut self,
        ranges: Vec<Range<usize>>,
        from: &str,
        to: &str,
        apply: bool,
    ) -> Result<(SelectionReview, usize)> {
        let (from, to) = (edit_rgb(from)?, edit_rgb(to)?);
        let (before, _) = self.measure_paint(&ranges, false)?;
        let mut scene = self.scene.clone();
        let replacement = hex(to);
        let mut matched = 0;
        for i in ranges.iter().cloned().flatten() {
            let color = match &mut scene.commands[i] {
                DrawCommand::CurveStroke { brush, .. } => &mut brush.color,
                DrawCommand::Fur { color, .. }
                | DrawCommand::Graphite { color, .. }
                | DrawCommand::Watercolor { color, .. }
                | DrawCommand::FillPath { color, .. }
                | DrawCommand::SmoothFill { color, .. }
                | DrawCommand::LitFill { color, .. } => color,
                _ => anyhow::bail!("unsupported stroke"),
            };
            if parse_hex_rgb(color)? == from {
                matched += 1;
                color.clone_from(&replacement);
            }
        }
        ensure!(matched > 0, "no matching base color in selection");
        if from == to {
            return Ok((
                Review {
                    before,
                    after: None,
                    range: ranges,
                },
                0,
            ));
        }
        Ok((
            self.finish_review(scene, ranges, before, false, apply)?,
            matched,
        ))
    }

    pub fn review_ranges(
        &mut self,
        ranges: Vec<Range<usize>>,
        mut edit: Correction,
        apply: bool,
    ) -> Result<Review<Vec<Range<usize>>>> {
        ensure!(
            ranges.len() == 1 || (!edit.front && !edit.auto_place),
            "front and auto_place require one continuous range"
        );
        ensure!(
            !edit.auto_place || (edit.center.is_none() && edit.target.is_none() && !edit.front),
            "use auto_place alone"
        );
        let (before, destination) = self.measure_paint(&ranges, edit.auto_place)?;
        let range = ranges[0].clone();
        if edit.auto_place {
            edit.center = destination;
        }
        if edit.center.is_none()
            && edit.target.is_none()
            && (!edit.front || range.end == self.command_count())
        {
            return Ok(Review {
                before,
                after: None,
                range: ranges,
            });
        }
        let [l, t, r, b] = before
            .bounds_px
            .ok_or_else(|| anyhow::anyhow!("selection has no paint"))?;
        let origin = [(l + r) as f32 * 0.5, (t + b) as f32 * 0.5];
        let (center, scale) = if let Some([x0, y0, x1, y1]) = edit.target {
            ensure!(
                edit.center.is_none() && x1 > x0 && y1 > y0,
                "use either center or target [left,top,right,bottom]"
            );
            (
                [(x0 + x1) * 0.5, (y0 + y1) * 0.5],
                ((x1 - x0) / (r - l) as f32).min((y1 - y0) / (b - t) as f32),
            )
        } else {
            (edit.center.unwrap_or(origin), 1.)
        };
        ensure!(
            scale.is_finite() && scale > 0.,
            "use a positive finite scale"
        );
        let [dx, dy] = std::array::from_fn(|i| center[i] - origin[i] * scale);
        if dx.abs() < 0.001
            && dy.abs() < 0.001
            && (scale - 1.).abs() < 0.000001
            && (!edit.front || range.end == self.command_count())
        {
            return Ok(Review {
                before,
                after: None,
                range: ranges,
            });
        }
        let mut scene = self.scene.clone();
        if dx != 0. || dy != 0. || scale != 1. {
            for i in ranges.iter().cloned().flatten() {
                let cmd = &mut scene.commands[i];
                *cmd = scale_draw_command(cmd, scale);
                let points = match cmd {
                    DrawCommand::CurveStroke { points, brush } => {
                        ensure!(brush.size <= 512., "scaled stroke exceeds 1024 pixels");
                        points
                    }
                    DrawCommand::Graphite { points, radius, .. }
                    | DrawCommand::Watercolor { points, radius, .. } => {
                        ensure!(*radius <= 512., "scaled stroke exceeds 1024 pixels");
                        points
                    }
                    DrawCommand::Fur { points, length, .. } => {
                        ensure!(*length <= 1024., "scaled hairs exceed 1024 pixels");
                        points
                    }
                    DrawCommand::LitFill { vertices, .. }
                    | DrawCommand::FillPath { vertices, .. }
                    | DrawCommand::SmoothFill { vertices, .. } => vertices,
                    _ => unreachable!("validated by measure_paint"),
                };
                for p in points {
                    p.x += dx;
                    p.y += dy;
                    ensure!((0.0..=self.width as f32).contains(&p.x)
                        && (0.0..=self.height as f32).contains(&p.y),
                        "correction moves points off the page, reduce scale or move the target inward");
                }
            }
        }
        let result = if edit.front {
            scene.commands[range.start..].rotate_left(range.len());
            let start = scene.commands.len() - range.len();
            scene.object_ids = scene
                .object_ids
                .into_iter()
                .map(|(i, id)| {
                    let index = if i < range.start {
                        i
                    } else if i < range.end {
                        start + (i - range.start)
                    } else {
                        i - range.len()
                    };
                    (index, id)
                })
                .collect();
            std::iter::once(start..scene.commands.len()).collect()
        } else {
            ranges
        };
        self.finish_review(scene, result, before, edit.auto_place, apply)
    }

    fn finish_review(
        &mut self,
        scene: SceneState,
        result: Vec<Range<usize>>,
        before: Measurement,
        auto_place: bool,
        apply: bool,
    ) -> Result<SelectionReview> {
        let mut staged = Canvas::new(self.width, self.height, self.dpi, None)?;
        staged.id = self.id.clone();
        staged.restore_scene(scene)?;
        let (after, _) = staged.measure_paint(&result, false)?;
        if auto_place {
            ensure!(
                !after.touches_edge && after.covered_percent == 0.,
                "automatic placement could not clear the edges, try a smaller target"
            );
        }
        ensure!(
            after.painted_pixels > 0,
            "correction leaves no paint, increase scale"
        );
        if apply {
            self.commit_group(staged);
        }
        Ok(Review {
            before,
            after: Some(after),
            range: result,
        })
    }
}
