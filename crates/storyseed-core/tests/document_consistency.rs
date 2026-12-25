use base64::Engine;
use image::ImageEncoder;
use storyseed_core::*;
use sha2::{Digest, Sha256};
use std::path::PathBuf;

fn snapshot_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("document-snapshots")
}

fn save_and_verify(canvas: &Canvas, name: &str) {
    let dir = snapshot_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let png_path = dir.join(format!("{name}.png"));
    let hash_path = dir.join(format!("{name}.sha256"));

    let png_bytes = canvas.encode(ExportFormat::Png, Some(2)).unwrap();
    std::fs::write(&png_path, &png_bytes).unwrap();

    let hash = hex::encode(Sha256::digest(canvas.render()));
    if hash_path.exists() {
        let expected = std::fs::read_to_string(&hash_path).unwrap();
        assert_eq!(hash, expected.trim(), "Snapshot mismatch for {name}");
    } else {
        std::fs::write(&hash_path, &hash).unwrap();
    }
}

fn demo_brush(color: &str) -> Brush {
    Brush {
        r#type: BrushType::Round,
        size: 10.0,
        hardness: 0.8,
        opacity: 0.9,
        color: color.into(),
        spacing: 0.2,
        flow: 1.0,
        blend_mode: BlendMode::Normal,
        angle: 0.0,
        size_jitter: 0.0,
        opacity_jitter: 0.0,
        texture: BrushTexture::None,
        color_end: None,
        size_end: None,
        wetness: 0.0,
        tip_image: None,
        angle_follow_stroke: false,
        position_jitter: 0.0,
    }
}

fn scene_with_new_primitives() -> Canvas {
    let mut c = Canvas::new(600, 420, 72, Some("#f7f4ef")).unwrap();
    c.apply_commands(&[
        DrawCommand::LayerCreate {
            name: "shapes".into(),
            opacity: 1.0,
        },
        DrawCommand::Polygon {
            cx: 110.0,
            cy: 110.0,
            r: 70.0,
            sides: 6,
            rotation: 30.0,
            fill: Some("#5b8def".into()),
            stroke: Some("#1a1a1a".into()),
            stroke_width: 3.0,
            opacity: 0.95,
        },
        DrawCommand::Bezier {
            points: vec![
                Point::new(220.0, 160.0, 0.5),
                Point::new(300.0, 40.0, 1.0),
                Point::new(420.0, 220.0, 0.8),
                Point::new(520.0, 120.0, 0.4),
            ],
            brush: {
                let mut b = demo_brush("#d9485f");
                b.size = 16.0;
                b.angle_follow_stroke = true;
                b
            },
        },
        DrawCommand::TextBox {
            x: 40.0,
            y: 240.0,
            width: 260.0,
            height: 120.0,
            text: "StorySeed text box wraps content and keeps alignment stable.".into(),
            font_size: 24.0,
            color: "#2c2c34".into(),
            font_weight: "bold".into(),
            align: "left".into(),
            line_height: Some(30.0),
            opacity: 1.0,
        },
        DrawCommand::TextBox {
            x: 320.0,
            y: 240.0,
            width: 220.0,
            height: 120.0,
            text: "Centered layout".into(),
            font_size: 24.0,
            color: "#2c2c34".into(),
            font_weight: "regular".into(),
            align: "center".into(),
            line_height: Some(30.0),
            opacity: 1.0,
        },
    ])
    .unwrap();
    c
}

#[test]
fn ref_new_primitives() {
    let canvas = scene_with_new_primitives();
    save_and_verify(&canvas, "ref_new_primitives");
}

#[test]
fn ref_smudge_and_reload_consistency() {
    let mut canvas = Canvas::new(480, 320, 72, Some("#ffffff")).unwrap();
    canvas
        .apply_commands(&[
            DrawCommand::LayerCreate {
                name: "paint".into(),
                opacity: 1.0,
            },
            DrawCommand::Stroke {
                points: vec![
                    Point::new(80.0, 200.0, 1.0),
                    Point::new(180.0, 120.0, 1.0),
                    Point::new(300.0, 220.0, 1.0),
                ],
                brush: {
                    let mut b = demo_brush("#4a7c59");
                    b.size = 28.0;
                    b.texture = BrushTexture::Bristle;
                    b
                },
            },
            DrawCommand::Stroke {
                points: vec![
                    Point::new(110.0, 210.0, 1.0),
                    Point::new(240.0, 160.0, 1.0),
                    Point::new(360.0, 210.0, 1.0),
                ],
                brush: {
                    let mut b = demo_brush("#d07a32");
                    b.size = 24.0;
                    b.texture = BrushTexture::Bristle;
                    b
                },
            },
            DrawCommand::Smudge {
                points: vec![
                    Point::new(120.0, 190.0, 1.0),
                    Point::new(210.0, 165.0, 1.0),
                    Point::new(320.0, 195.0, 1.0),
                ],
                size: 26.0,
                strength: 0.45,
            },
        ])
        .unwrap();

    let before = canvas.render();
    let export = canvas.encode(ExportFormat::Png, Some(2)).unwrap();
    assert!(!export.is_empty());

    let path = std::env::temp_dir().join("storyseed-consistency.storyseed");
    canvas.save_project(path.to_str().unwrap()).unwrap();
    let loaded = Canvas::load_project(path.to_str().unwrap()).unwrap();
    let after = loaded.render();
    assert_eq!(before, after, "render after reload should match preview");
    let _ = std::fs::remove_file(path);

    save_and_verify(&loaded, "ref_smudge_and_reload_consistency");
}

fn embedded_test_image() -> String {
    let w: u32 = 16;
    let h: u32 = 16;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let idx = ((y * w + x) * 4) as usize;
            rgba[idx] = (x * 16) as u8;
            rgba[idx + 1] = (y * 16) as u8;
            rgba[idx + 2] = 128;
            rgba[idx + 3] = 255;
        }
    }
    let mut png_buf: Vec<u8> = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut png_buf);
    encoder
        .write_image(&rgba, w, h, image::ExtendedColorType::Rgba8)
        .unwrap();
    base64::engine::general_purpose::STANDARD.encode(&png_buf)
}

#[test]
fn ref_image_mask_clip_path_and_inspect() {
    let embedded = embedded_test_image();
    let mut canvas = Canvas::new(360, 240, 72, Some("#f8fafc")).unwrap();
    canvas
        .apply_commands(&[
            DrawCommand::LayerCreate {
                name: "art".into(),
                opacity: 1.0,
            },
            DrawCommand::Image {
                x: 36.0,
                y: 40.0,
                width: 140.0,
                height: 140.0,
                data: embedded.clone(),
                opacity: 1.0,
            },
            DrawCommand::PathShape {
                segments: vec![
                    PathSegment::MoveTo { x: 200.0, y: 40.0 },
                    PathSegment::LineTo { x: 300.0, y: 40.0 },
                    PathSegment::CubicTo {
                        cx1: 340.0,
                        cy1: 40.0,
                        cx2: 340.0,
                        cy2: 180.0,
                        x: 300.0,
                        y: 180.0,
                    },
                    PathSegment::LineTo { x: 200.0, y: 180.0 },
                    PathSegment::Close,
                ],
                fill: Some("#5b8def".into()),
                stroke: Some("#1a1a1a".into()),
                stroke_width: 2.0,
                opacity: 0.9,
            },
            DrawCommand::PathStroke {
                segments: vec![
                    PathSegment::MoveTo { x: 36.0, y: 200.0 },
                    PathSegment::QuadTo {
                        cx: 110.0,
                        cy: 160.0,
                        x: 180.0,
                        y: 200.0,
                    },
                ],
                brush: {
                    let mut b = demo_brush("#d9485f");
                    b.size = 8.0;
                    b
                },
            },
            DrawCommand::ClipRect {
                x: 30.0,
                y: 35.0,
                width: 295.0,
                height: 175.0,
                radius: 8.0,
            },
            DrawCommand::MaskImage {
                x: 36.0,
                y: 40.0,
                width: 140.0,
                height: 140.0,
                data: embedded.clone(),
                invert: false,
            },
            DrawCommand::LayerCreate {
                name: "mask_src".into(),
                opacity: 1.0,
            },
            DrawCommand::Ellipse {
                cx: 250.0,
                cy: 110.0,
                rx: 90.0,
                ry: 70.0,
                fill: Some("#ffffff".into()),
                stroke: None,
                stroke_width: 0.0,
                opacity: 1.0,
            },
            DrawCommand::LayerSelect {
                layer: "art".into(),
            },
            DrawCommand::MaskLayer {
                layer: "mask_src".into(),
                invert: false,
            },
        ])
        .unwrap();

    let inspect = canvas.inspect();
    assert_eq!(inspect.command_count, 10);
    let art = inspect.layers.iter().find(|l| l.name == "art").unwrap();
    assert!(art.non_empty_pixels > 0);
    assert!(art.bounds.is_some());

    let before = canvas.render();
    let path = std::env::temp_dir().join("storyseed-v010-static.storyseed");
    canvas.save_project(path.to_str().unwrap()).unwrap();
    let loaded = Canvas::load_project(path.to_str().unwrap()).unwrap();
    let after = loaded.render();
    assert_eq!(
        before, after,
        "v0.10 replay should preserve image/path/mask/clip scene"
    );
    let _ = std::fs::remove_file(path);
    save_and_verify(&loaded, "ref_image_mask_clip_path_and_inspect");
}

#[test]
fn undo_redo_tracks_scene_state() {
    let mut canvas = Canvas::new(320, 200, 72, Some("#ffffff")).unwrap();
    canvas
        .apply_commands(&[
            DrawCommand::LayerCreate {
                name: "fg".into(),
                opacity: 1.0,
            },
            DrawCommand::SetPaperGrain {
                grain: PaperGrainType::Fine,
                intensity: 0.35,
            },
            DrawCommand::Translate { dx: 8.0, dy: 4.0 },
        ])
        .unwrap();
    let after_three = canvas.command_history().len();
    canvas.undo(1).unwrap();
    assert_eq!(canvas.command_history().len(), after_three - 1);
    canvas.redo(1).unwrap();
    assert_eq!(canvas.command_history().len(), after_three);
}
