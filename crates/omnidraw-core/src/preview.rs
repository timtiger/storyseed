use super::{alpha_blend_layer, Canvas, ExportFormat};
use image::{codecs::png::PngEncoder, ColorType, ImageEncoder};

impl Canvas {
    /// Composite a row at a time, so inspecting an 8K page does not require
    /// another full-size frame. Average in premultiplied alpha to avoid halos.
    pub fn preview_png(&self, edge: u32) -> anyhow::Result<(Vec<u8>, u32, u32)> {
        let longest = self.width.max(self.height);
        anyhow::ensure!(
            edge > 0 && self.width > 0 && self.height > 0,
            "empty preview"
        );
        if edge >= longest {
            return Ok((
                self.encode(ExportFormat::Png, None)?,
                self.width,
                self.height,
            ));
        }
        let scaled = |n: u32| {
            ((u64::from(n) * u64::from(edge) + u64::from(longest / 2)) / u64::from(longest)).max(1)
                as usize
        };
        let (w, h) = (scaled(self.width), scaled(self.height));
        let (sw, sh) = (self.width as usize, self.height as usize);
        let mut out = Vec::with_capacity(w * h * 4);
        let mut row = vec![0; sw * 4];
        let mut sums = vec![[0u64; 4]; w];
        for y in 0..h {
            sums.fill([0; 4]);
            let rows = y * sh / h..(y + 1) * sh / h;
            for sy in rows.clone() {
                row.fill(0);
                for layer in self.layers.iter().filter(|l| l.visible) {
                    let src = &layer.pixels[sy * sw * 4..(sy + 1) * sw * 4];
                    alpha_blend_layer(&mut row, src, layer.opacity);
                }
                for (x, sum) in sums.iter_mut().enumerate() {
                    let pixels = &row[x * sw / w * 4..(x + 1) * sw / w * 4];
                    for p in pixels.chunks_exact(4) {
                        let a = u64::from(p[3]);
                        for k in 0..3 {
                            sum[k] += u64::from(p[k]) * a;
                        }
                        sum[3] += a;
                    }
                }
            }
            for (x, sum) in sums.iter().enumerate() {
                let count = (rows.len() * ((x + 1) * sw / w - x * sw / w)) as u64;
                let a = sum[3];
                for c in &sum[..3] {
                    out.push(((c + a / 2) / a.max(1)) as u8);
                }
                out.push(((a + count / 2) / count) as u8);
            }
        }
        let mut bytes = Vec::new();
        PngEncoder::new(&mut bytes).write_image(
            &out,
            w as u32,
            h as u32,
            ColorType::Rgba8.into(),
        )?;
        Ok((bytes, w as u32, h as u32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_fast_paths_match_general_blending_for_all_alpha_bytes() {
        use crate::{alpha_blend_pixel, BlendMode};
        let src: Vec<u8> = (0..=255u8).flat_map(|a| [a, 255 - a, 87, a]).collect();
        for opacity in [0., 0.37, 1.] {
            for dst_alpha in [0, 125, 255] {
                let mut expected = [38, 160, 229, dst_alpha].repeat(256);
                let mut actual = expected.clone();
                for (i, px) in src.chunks_exact(4).enumerate() {
                    let a = (px[3] as f32 * opacity).round() as u8;
                    alpha_blend_pixel(
                        &mut expected,
                        i * 4,
                        [px[0], px[1], px[2], a],
                        BlendMode::Normal,
                    );
                }
                alpha_blend_layer(&mut actual, &src, opacity);
                assert_eq!(actual, expected);
            }
        }
    }

    #[test]
    fn preview_composites_visible_layers_without_dark_fringes() {
        let mut canvas = Canvas::new(4, 2, 72, None).unwrap();
        let mut foreground = canvas.layers[0].clone();
        foreground.opacity = 0.5;
        foreground.pixels[..4].copy_from_slice(&[255, 20, 80, 255]);
        canvas.layers.push(foreground);
        let mut hidden = canvas.layers[0].clone();
        hidden.visible = false;
        hidden.pixels.fill(255);
        canvas.layers.push(hidden);
        let before = canvas.render();
        let (png, w, h) = canvas.preview_png(2).unwrap();
        assert_eq!((w, h), (2, 1));
        let image = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(image.as_raw(), &[255, 20, 80, 32, 0, 0, 0, 0]);
        assert_eq!(canvas.render(), before);
        assert_eq!(canvas.revision, 1);
    }

    #[test]
    fn preview_preserves_aspect_rounds_and_never_upscales() {
        for (w, h, edge, expected) in [(1, 101, 2, (1, 2)), (7, 4, 5, (5, 3)), (3, 5, 9, (3, 5))] {
            let c = Canvas::new(w, h, 72, Some("#123456")).unwrap();
            assert!(c.preview_png(0).is_err());
            let (png, width, height) = c.preview_png(edge).unwrap();
            assert_eq!((width, height), expected);
            let im = image::load_from_memory(&png).unwrap().to_rgba8();
            assert_eq!(im.dimensions(), expected);
            assert!(im.pixels().all(|p| p.0 == [18, 52, 86, 255]));
        }
    }

    #[test]
    fn huge_supersampled_export_fails_before_allocating_or_replaying() {
        let mut c = Canvas::new(1, 1, 72, None).unwrap();
        for (w, h) in [(8192, 8192), (7680, 4320)] {
            c.width = w;
            c.height = h;
            let err = c
                .encode_with_supersampling(ExportFormat::Png, None, Some(4))
                .unwrap_err();
            assert!(err.to_string().contains("Reduce supersampling"));
        }
    }
}
