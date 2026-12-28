//! Render captions with the same fonts as the canvas. No subtitle text or
//! user paths are interpolated into FFmpeg's filter expressions.
use anyhow::{ensure, Result};
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use storyseed_core::{Canvas, DrawCommand, ExportFormat};
use uuid::Uuid;

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Caption {
    /// Start in seconds on the finished timeline.
    pub(super) start: f64,
    /// Exclusive end in seconds, rounded to the nearest frame.
    pub(super) end: f64,
    /// Up to 56 characters, with one optional line break.
    pub(super) text: String,
}

impl Caption {
    pub(super) fn frames(&self) -> (u32, u32) {
        (
            (self.start * 30.).round() as u32,
            (self.end * 30.).round() as u32,
        )
    }
}

pub(super) fn validate(captions: &[Caption], frames: u32) -> Result<()> {
    ensure!(captions.len() <= 24, "use at most 24 captions");
    let mut previous = 0;
    for (i, c) in captions.iter().enumerate() {
        let (start, end) = c.frames();
        ensure!(
            c.start >= 0. && start >= previous && end > start && end <= frames,
            "caption {} must be ordered, non-overlapping and within the finished video",
            i + 1
        );
        ensure!(
            c.text.chars().count() <= 56
                && c.text.split('\n').count() <= 2
                && c.text.split('\n').all(|s| !s.trim().is_empty())
                && c.text.chars().all(|ch| !ch.is_control() || ch == '\n'),
            "caption {} needs 1–2 non-empty lines, at most 56 characters",
            i + 1
        );
        previous = end;
    }
    Ok(())
}

fn layout(text: &str, width: f32, px: f32) -> Vec<&str> {
    if text.contains('\n') {
        return text.split('\n').map(str::trim).collect();
    }
    let measure = |s| Canvas::measure_text_width_str(s, px, true);
    if measure(text) <= width {
        return vec![text];
    }
    // Prefer a balanced break between words, allowing CJK breaks anywhere.
    let cut = text.char_indices().skip(1).min_by_key(|&(index, ch)| {
        let (a, b) = text.split_at(index);
        let penalty =
            if ch.is_ascii_alphanumeric() && a.ends_with(|c: char| c.is_ascii_alphanumeric()) {
                3. * px
            } else {
                0.
            };
        (measure(a.trim()).max(measure(b.trim())) + penalty).to_bits()
    });
    match cut {
        Some((i, _)) => vec![text[..i].trim(), text[i..].trim()],
        None => vec![text],
    }
}

fn render(text: &str, w: u32, h: u32) -> Result<Vec<u8>> {
    let safe = w as f32 * 0.84;
    let mut px = (w.min(h) as f32 * 0.055).max(6.);
    let lines = layout(text.trim(), safe, px);
    let measure = |size| {
        lines
            .iter()
            .map(|line| Canvas::measure_text_width_str(line, size, true))
            .fold(0., f32::max)
    };
    px *= (safe / measure(px)).min(1.);
    let width = (measure(px) + 1.35 * px).ceil() as u32;
    let height = ((0.55 + 1.32 * lines.len() as f32) * px).ceil() as u32;
    let mut canvas = Canvas::new(width, height, 96, None)?;
    let mut commands = vec![DrawCommand::Rect {
        x: 0.,
        y: 0.,
        width: width as f32,
        height: height as f32,
        radius: px * 0.34,
        fill: Some("#101729".into()),
        stroke: None,
        stroke_width: 0.,
        opacity: 0.82,
    }];
    for (index, line) in lines.into_iter().enumerate() {
        commands.push(DrawCommand::Text {
            x: width as f32 * 0.5,
            y: px * (1.29 + 1.32 * index as f32),
            text: line.into(),
            font_size: px,
            color: "#FFFFFF".into(),
            font_weight: "bold".into(),
            align: "center".into(),
            opacity: 1.,
        });
    }
    canvas.apply_commands(&commands)?;
    canvas.encode(ExportFormat::Png, None)
}

#[derive(Default)]
pub(super) struct Plates(Vec<PathBuf>);

impl Plates {
    pub(super) fn write(
        &mut self,
        destination: &Path,
        cue: &Caption,
        w: u32,
        h: u32,
    ) -> Result<&Path> {
        let png = render(&cue.text, w, h)?;
        let path = destination.with_file_name(format!(".caption-{}.png", Uuid::new_v4()));
        let mut file = fs::File::create_new(&path)?;
        self.0.push(path);
        file.write_all(&png)?;
        Ok(self.0.last().unwrap())
    }
}
impl Drop for Plates {
    fn drop(&mut self) {
        for path in &self.0 {
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captions_use_exclusive_end_frames() {
        let cue = |start, end| Caption {
            start,
            end,
            text: "字幕".into(),
        };
        assert!(validate(&[cue(0., 0.5), cue(0.5, 1.)], 30).is_ok());
        assert!(validate(&[cue(0., 0.5), cue(0.46, 1.)], 30).is_err());
        assert!(validate(&[cue(0., 0.01)], 30).is_err());
        assert!(validate(&[cue(0., 1.)], 29).is_err());
        let many: Vec<_> = (0..25).map(|i| cue(i as f64, i as f64 + 1.)).collect();
        assert!(validate(&many[..24], 900).is_ok());
        assert!(validate(&many, 900).is_err());
    }

    #[test]
    fn caption_artwork_fits_landscape_and_portrait() {
        for text in [
            "你好，世界！",
            "Long captions will break at spaces if possible",
            "第一行\n第二行",
        ] {
            for (w, h) in [(1280, 720), (360, 640), (320, 320)] {
                let bytes = render(text, w, h).unwrap();
                let image = image::load_from_memory(&bytes).unwrap().to_rgba8();
                assert!(image.width() < w && image.height() < h / 4);
                assert!(image.pixels().any(|p| p.0[0] > 200 && p.0[3] > 150));
            }
        }
        assert_eq!(layout("Jump with me", 60., 20.), vec!["Jump", "with me"]);
    }
}
