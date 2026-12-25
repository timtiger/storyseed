//! Five showcase scenes to validate StorySeed across different creative domains.

use storyseed_core::*;
use sha2::{Digest, Sha256};
use std::path::PathBuf;

fn output_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn snapshot_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("showcase-snapshots")
}

fn save(canvas: &Canvas, name: &str) {
    let dir = output_dir();
    let path = dir.join(format!("{name}.png"));
    let png = canvas.encode(ExportFormat::Png, None).unwrap();
    std::fs::write(&path, &png).unwrap();
    let snapshot_dir = snapshot_dir();
    std::fs::create_dir_all(&snapshot_dir).unwrap();
    let hash_path = snapshot_dir.join(format!("{name}.sha256"));
    let pixels = canvas.render();
    let hash = hex::encode(Sha256::digest(&pixels));
    if hash_path.exists() {
        let expected = std::fs::read_to_string(&hash_path).unwrap();
        assert_eq!(
            hash,
            expected.trim(),
            "Showcase snapshot mismatch for {name}"
        );
    } else {
        std::fs::write(&hash_path, &hash).unwrap();
    }
    eprintln!("Saved: {}", path.display());
}

fn brush(size: f32, color: &str) -> Brush {
    Brush {
        r#type: BrushType::Round,
        size,
        hardness: 1.0,
        opacity: 1.0,
        color: color.into(),
        spacing: 0.25,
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

// ============================================================================
// Scene 1: Logo Design — "StorySeed" logo
// ============================================================================
#[test]
fn scene_logo() {
    let mut c = Canvas::new(800, 400, 72, Some("#ffffff")).unwrap();

    // Background gradient band
    c.apply_commands(&[
        DrawCommand::LayerCreate {
            name: "bg".into(),
            opacity: 1.0,
        },
        DrawCommand::Gradient {
            gradient_type: "linear".into(),
            x1: 0.0,
            y1: 0.0,
            x2: 800.0,
            y2: 0.0,
            radius: 0.0,
            color_start: "#1a1a2e".into(),
            color_end: "#16213e".into(),
            opacity: 1.0,
        },
    ])
    .unwrap();

    // Geometric icon: overlapping circles
    c.apply_commands(&[
        DrawCommand::LayerCreate {
            name: "icon".into(),
            opacity: 1.0,
        },
        DrawCommand::Ellipse {
            cx: 160.0,
            cy: 200.0,
            rx: 65.0,
            ry: 65.0,
            fill: Some("#0f3460".into()),
            stroke: Some("#e94560".into()),
            stroke_width: 3.0,
            opacity: 0.9,
        },
        DrawCommand::Ellipse {
            cx: 210.0,
            cy: 180.0,
            rx: 55.0,
            ry: 55.0,
            fill: Some("#533483".into()),
            stroke: Some("#e94560".into()),
            stroke_width: 3.0,
            opacity: 0.85,
        },
        DrawCommand::Ellipse {
            cx: 195.0,
            cy: 230.0,
            rx: 45.0,
            ry: 45.0,
            fill: Some("#e94560".into()),
            stroke: None,
            stroke_width: 0.0,
            opacity: 0.8,
        },
    ])
    .unwrap();

    // Brush stroke accent through the icon
    c.apply_commands(&[DrawCommand::Stroke {
        points: (0..30)
            .map(|i| {
                let t = i as f32 / 29.0;
                let x = 120.0 + t * 140.0;
                let y = 200.0 + (t * std::f32::consts::PI * 1.5).sin() * 30.0;
                Point::new(x, y, 0.3 + 0.7 * (t * std::f32::consts::PI).sin())
            })
            .collect(),
        brush: {
            let mut b = brush(8.0, "#e94560");
            b.color_end = Some("#533483".into());
            b.size_end = Some(2.0);
            b
        },
    }])
    .unwrap();

    // Text "StorySeed"
    c.apply_commands(&[
        DrawCommand::LayerCreate {
            name: "text".into(),
            opacity: 1.0,
        },
        DrawCommand::Text {
            x: 290.0,
            y: 220.0,
            text: "StorySeed".into(),
            font_size: 72.0,
            color: "#ffffff".into(),
            font_weight: "bold".into(),
            align: "left".into(),
            opacity: 1.0,
        },
        DrawCommand::Text {
            x: 295.0,
            y: 270.0,
            text: "AI-Powered Creative Engine".into(),
            font_size: 20.0,
            color: "#a0a0b0".into(),
            font_weight: "regular".into(),
            align: "left".into(),
            opacity: 0.8,
        },
    ])
    .unwrap();

    // Subtle line separator
    c.apply_commands(&[DrawCommand::Line {
        x1: 290.0,
        y1: 240.0,
        x2: 700.0,
        y2: 240.0,
        width: 1.0,
        color: "#e94560".into(),
        opacity: 0.4,
    }])
    .unwrap();

    save(&c, "scene_logo");
}

// ============================================================================
// Scene 2: UI Design — Mobile login screen
// ============================================================================
#[test]
fn scene_ui_design() {
    let mut c = Canvas::new(375, 812, 72, Some("#f8f9fa")).unwrap();

    // Status bar area
    c.apply_commands(&[
        DrawCommand::LayerCreate {
            name: "statusbar".into(),
            opacity: 1.0,
        },
        DrawCommand::Rect {
            x: 0.0,
            y: 0.0,
            width: 375.0,
            height: 44.0,
            radius: 0.0,
            fill: Some("#ffffff".into()),
            stroke: None,
            stroke_width: 0.0,
            opacity: 1.0,
        },
        DrawCommand::Text {
            x: 165.0,
            y: 30.0,
            text: "9:41".into(),
            font_size: 15.0,
            color: "#000000".into(),
            font_weight: "bold".into(),
            align: "left".into(),
            opacity: 1.0,
        },
    ])
    .unwrap();

    // Header gradient
    c.apply_commands(&[
        DrawCommand::LayerCreate {
            name: "header".into(),
            opacity: 1.0,
        },
        DrawCommand::Rect {
            x: 0.0,
            y: 44.0,
            width: 375.0,
            height: 200.0,
            radius: 0.0,
            fill: Some("#4361ee".into()),
            stroke: None,
            stroke_width: 0.0,
            opacity: 1.0,
        },
        DrawCommand::Gradient {
            gradient_type: "linear".into(),
            x1: 0.0,
            y1: 44.0,
            x2: 375.0,
            y2: 244.0,
            radius: 0.0,
            color_start: "#4361ee".into(),
            color_end: "#3a0ca3".into(),
            opacity: 0.5,
        },
        // App icon circle
        DrawCommand::Ellipse {
            cx: 187.5,
            cy: 130.0,
            rx: 35.0,
            ry: 35.0,
            fill: Some("#ffffff".into()),
            stroke: None,
            stroke_width: 0.0,
            opacity: 0.15,
        },
        DrawCommand::Ellipse {
            cx: 187.5,
            cy: 130.0,
            rx: 25.0,
            ry: 25.0,
            fill: Some("#ffffff".into()),
            stroke: None,
            stroke_width: 0.0,
            opacity: 0.2,
        },
        DrawCommand::Text {
            x: 130.0,
            y: 200.0,
            text: "Welcome Back".into(),
            font_size: 24.0,
            color: "#ffffff".into(),
            font_weight: "bold".into(),
            align: "left".into(),
            opacity: 1.0,
        },
        DrawCommand::Text {
            x: 115.0,
            y: 225.0,
            text: "Sign in to continue".into(),
            font_size: 14.0,
            color: "#ffffff".into(),
            font_weight: "regular".into(),
            align: "left".into(),
            opacity: 0.7,
        },
    ])
    .unwrap();

    // Form card
    c.apply_commands(&[
        DrawCommand::LayerCreate {
            name: "form".into(),
            opacity: 1.0,
        },
        // Card background
        DrawCommand::Rect {
            x: 24.0,
            y: 264.0,
            width: 327.0,
            height: 320.0,
            radius: 16.0,
            fill: Some("#ffffff".into()),
            stroke: None,
            stroke_width: 0.0,
            opacity: 1.0,
        },
        DrawCommand::Shadow {
            offset_x: 0.0,
            offset_y: 4.0,
            blur_radius: 20.0,
            color: "#000000".into(),
            opacity: 0.08,
        },
        // Email field label
        DrawCommand::Text {
            x: 48.0,
            y: 310.0,
            text: "Email".into(),
            font_size: 13.0,
            color: "#6c757d".into(),
            font_weight: "regular".into(),
            align: "left".into(),
            opacity: 1.0,
        },
        // Email input
        DrawCommand::Rect {
            x: 48.0,
            y: 318.0,
            width: 279.0,
            height: 44.0,
            radius: 8.0,
            fill: Some("#f1f3f5".into()),
            stroke: Some("#dee2e6".into()),
            stroke_width: 1.0,
            opacity: 1.0,
        },
        DrawCommand::Text {
            x: 60.0,
            y: 348.0,
            text: "your@email.com".into(),
            font_size: 15.0,
            color: "#adb5bd".into(),
            font_weight: "regular".into(),
            align: "left".into(),
            opacity: 1.0,
        },
        // Password field label
        DrawCommand::Text {
            x: 48.0,
            y: 400.0,
            text: "Password".into(),
            font_size: 13.0,
            color: "#6c757d".into(),
            font_weight: "regular".into(),
            align: "left".into(),
            opacity: 1.0,
        },
        // Password input
        DrawCommand::Rect {
            x: 48.0,
            y: 408.0,
            width: 279.0,
            height: 44.0,
            radius: 8.0,
            fill: Some("#f1f3f5".into()),
            stroke: Some("#dee2e6".into()),
            stroke_width: 1.0,
            opacity: 1.0,
        },
        DrawCommand::Text {
            x: 60.0,
            y: 438.0,
            text: "************".into(),
            font_size: 15.0,
            color: "#adb5bd".into(),
            font_weight: "regular".into(),
            align: "left".into(),
            opacity: 1.0,
        },
        // Forgot password
        DrawCommand::Text {
            x: 220.0,
            y: 478.0,
            text: "Forgot Password?".into(),
            font_size: 12.0,
            color: "#4361ee".into(),
            font_weight: "regular".into(),
            align: "left".into(),
            opacity: 1.0,
        },
        // Sign In button
        DrawCommand::Rect {
            x: 48.0,
            y: 500.0,
            width: 279.0,
            height: 48.0,
            radius: 12.0,
            fill: Some("#4361ee".into()),
            stroke: None,
            stroke_width: 0.0,
            opacity: 1.0,
        },
        DrawCommand::Text {
            x: 152.0,
            y: 532.0,
            text: "Sign In".into(),
            font_size: 17.0,
            color: "#ffffff".into(),
            font_weight: "bold".into(),
            align: "left".into(),
            opacity: 1.0,
        },
    ])
    .unwrap();

    // Bottom social / signup
    c.apply_commands(&[
        DrawCommand::LayerCreate {
            name: "bottom".into(),
            opacity: 1.0,
        },
        // Divider
        DrawCommand::Line {
            x1: 48.0,
            y1: 630.0,
            x2: 150.0,
            y2: 630.0,
            width: 1.0,
            color: "#dee2e6".into(),
            opacity: 0.5,
        },
        DrawCommand::Text {
            x: 162.0,
            y: 635.0,
            text: "OR".into(),
            font_size: 12.0,
            color: "#adb5bd".into(),
            font_weight: "regular".into(),
            align: "left".into(),
            opacity: 1.0,
        },
        DrawCommand::Line {
            x1: 195.0,
            y1: 630.0,
            x2: 327.0,
            y2: 630.0,
            width: 1.0,
            color: "#dee2e6".into(),
            opacity: 0.5,
        },
        // Social buttons
        DrawCommand::Rect {
            x: 90.0,
            y: 660.0,
            width: 80.0,
            height: 44.0,
            radius: 10.0,
            fill: None,
            stroke: Some("#dee2e6".into()),
            stroke_width: 1.0,
            opacity: 1.0,
        },
        DrawCommand::Text {
            x: 118.0,
            y: 690.0,
            text: "G".into(),
            font_size: 20.0,
            color: "#ea4335".into(),
            font_weight: "bold".into(),
            align: "left".into(),
            opacity: 1.0,
        },
        DrawCommand::Rect {
            x: 200.0,
            y: 660.0,
            width: 80.0,
            height: 44.0,
            radius: 10.0,
            fill: None,
            stroke: Some("#dee2e6".into()),
            stroke_width: 1.0,
            opacity: 1.0,
        },
        DrawCommand::Text {
            x: 230.0,
            y: 690.0,
            text: "f".into(),
            font_size: 20.0,
            color: "#1877f2".into(),
            font_weight: "bold".into(),
            align: "left".into(),
            opacity: 1.0,
        },
        // Sign up prompt
        DrawCommand::Text {
            x: 95.0,
            y: 760.0,
            text: "Don't have an account?  Sign Up".into(),
            font_size: 14.0,
            color: "#6c757d".into(),
            font_weight: "regular".into(),
            align: "left".into(),
            opacity: 1.0,
        },
    ])
    .unwrap();

    save(&c, "scene_ui_design");
}

// ============================================================================
// Scene 3: Comic strip — 4-panel manga-style
// ============================================================================
#[test]
fn scene_comic() {
    let mut c = Canvas::new(800, 600, 72, Some("#ffffff")).unwrap();

    // Panel borders (2x2 grid)
    c.apply_commands(&[
        DrawCommand::LayerCreate {
            name: "panels".into(),
            opacity: 1.0,
        },
        // Panel 1 (top-left)
        DrawCommand::Rect {
            x: 20.0,
            y: 20.0,
            width: 370.0,
            height: 270.0,
            radius: 0.0,
            fill: Some("#f0f4ff".into()),
            stroke: Some("#1a1a1a".into()),
            stroke_width: 3.0,
            opacity: 1.0,
        },
        // Panel 2 (top-right)
        DrawCommand::Rect {
            x: 410.0,
            y: 20.0,
            width: 370.0,
            height: 270.0,
            radius: 0.0,
            fill: Some("#fff8f0".into()),
            stroke: Some("#1a1a1a".into()),
            stroke_width: 3.0,
            opacity: 1.0,
        },
        // Panel 3 (bottom-left)
        DrawCommand::Rect {
            x: 20.0,
            y: 310.0,
            width: 370.0,
            height: 270.0,
            radius: 0.0,
            fill: Some("#f0fff0".into()),
            stroke: Some("#1a1a1a".into()),
            stroke_width: 3.0,
            opacity: 1.0,
        },
        // Panel 4 (bottom-right)
        DrawCommand::Rect {
            x: 410.0,
            y: 310.0,
            width: 370.0,
            height: 270.0,
            radius: 0.0,
            fill: Some("#fff0f0".into()),
            stroke: Some("#1a1a1a".into()),
            stroke_width: 3.0,
            opacity: 1.0,
        },
    ])
    .unwrap();

    // Panel 1: Character (simple stick-figure style with expressive lines)
    c.apply_commands(&[
        DrawCommand::LayerCreate {
            name: "p1_char".into(),
            opacity: 1.0,
        },
        // Head
        DrawCommand::Ellipse {
            cx: 160.0,
            cy: 110.0,
            rx: 35.0,
            ry: 40.0,
            fill: Some("#ffe4c4".into()),
            stroke: Some("#2a2a2a".into()),
            stroke_width: 2.5,
            opacity: 1.0,
        },
        // Eyes
        DrawCommand::Ellipse {
            cx: 148.0,
            cy: 105.0,
            rx: 5.0,
            ry: 7.0,
            fill: Some("#2a2a2a".into()),
            stroke: None,
            stroke_width: 0.0,
            opacity: 1.0,
        },
        DrawCommand::Ellipse {
            cx: 172.0,
            cy: 105.0,
            rx: 5.0,
            ry: 7.0,
            fill: Some("#2a2a2a".into()),
            stroke: None,
            stroke_width: 0.0,
            opacity: 1.0,
        },
        // Smile
        DrawCommand::Stroke {
            points: (0..15)
                .map(|i| {
                    let t = i as f32 / 14.0;
                    let x = 150.0 + t * 20.0;
                    let y = 120.0 + (t * std::f32::consts::PI).sin() * 5.0;
                    Point::new(x, y, 1.0)
                })
                .collect(),
            brush: brush(2.0, "#2a2a2a"),
        },
        // Body
        DrawCommand::Line {
            x1: 160.0,
            y1: 150.0,
            x2: 160.0,
            y2: 220.0,
            width: 3.0,
            color: "#2a2a2a".into(),
            opacity: 1.0,
        },
        // Arms up (excited)
        DrawCommand::Line {
            x1: 160.0,
            y1: 170.0,
            x2: 120.0,
            y2: 140.0,
            width: 2.5,
            color: "#2a2a2a".into(),
            opacity: 1.0,
        },
        DrawCommand::Line {
            x1: 160.0,
            y1: 170.0,
            x2: 200.0,
            y2: 140.0,
            width: 2.5,
            color: "#2a2a2a".into(),
            opacity: 1.0,
        },
        // Legs
        DrawCommand::Line {
            x1: 160.0,
            y1: 220.0,
            x2: 140.0,
            y2: 265.0,
            width: 2.5,
            color: "#2a2a2a".into(),
            opacity: 1.0,
        },
        DrawCommand::Line {
            x1: 160.0,
            y1: 220.0,
            x2: 180.0,
            y2: 265.0,
            width: 2.5,
            color: "#2a2a2a".into(),
            opacity: 1.0,
        },
    ])
    .unwrap();

    // Speech bubbles
    c.apply_commands(&[
        DrawCommand::LayerCreate {
            name: "bubbles".into(),
            opacity: 1.0,
        },
        // Panel 1 bubble
        DrawCommand::Ellipse {
            cx: 290.0,
            cy: 80.0,
            rx: 80.0,
            ry: 35.0,
            fill: Some("#ffffff".into()),
            stroke: Some("#2a2a2a".into()),
            stroke_width: 2.0,
            opacity: 1.0,
        },
        DrawCommand::Text {
            x: 230.0,
            y: 87.0,
            text: "Let's draw!".into(),
            font_size: 18.0,
            color: "#2a2a2a".into(),
            font_weight: "bold".into(),
            align: "left".into(),
            opacity: 1.0,
        },
        // Panel 2: thinking face + thought bubble
        DrawCommand::Ellipse {
            cx: 560.0,
            cy: 110.0,
            rx: 35.0,
            ry: 40.0,
            fill: Some("#ffe4c4".into()),
            stroke: Some("#2a2a2a".into()),
            stroke_width: 2.5,
            opacity: 1.0,
        },
        DrawCommand::Text {
            x: 548.0,
            y: 115.0,
            text: "?_?".into(),
            font_size: 16.0,
            color: "#2a2a2a".into(),
            font_weight: "regular".into(),
            align: "left".into(),
            opacity: 1.0,
        },
        // Thought bubble
        DrawCommand::Ellipse {
            cx: 660.0,
            cy: 60.0,
            rx: 70.0,
            ry: 30.0,
            fill: Some("#ffffff".into()),
            stroke: Some("#2a2a2a".into()),
            stroke_width: 2.0,
            opacity: 1.0,
        },
        DrawCommand::Text {
            x: 610.0,
            y: 67.0,
            text: "Hmm...what?".into(),
            font_size: 15.0,
            color: "#2a2a2a".into(),
            font_weight: "regular".into(),
            align: "left".into(),
            opacity: 1.0,
        },
        // Panel 3 action text
        DrawCommand::Text {
            x: 80.0,
            y: 460.0,
            text: "* DRAWING INTENSIFIES *".into(),
            font_size: 16.0,
            color: "#e94560".into(),
            font_weight: "bold".into(),
            align: "left".into(),
            opacity: 0.8,
        },
        // Speed lines
    ])
    .unwrap();

    // Panel 3 speed lines
    c.apply_commands(&[DrawCommand::LayerCreate {
        name: "fx".into(),
        opacity: 0.3,
    }])
    .unwrap();
    for i in 0..8 {
        let angle = -0.3 + i as f32 * 0.08;
        let x1 = 30.0;
        let y1 = 320.0 + i as f32 * 30.0;
        let x2 = 380.0;
        let y2 = y1 + angle * 200.0;
        c.apply_commands(&[DrawCommand::Line {
            x1,
            y1,
            x2,
            y2,
            width: 1.5,
            color: "#2a2a2a".into(),
            opacity: 1.0,
        }])
        .unwrap();
    }

    // Panel 4: result — a small painting within the panel
    c.apply_commands(&[
        DrawCommand::LayerCreate {
            name: "p4".into(),
            opacity: 1.0,
        },
        // Mini canvas
        DrawCommand::Rect {
            x: 450.0,
            y: 350.0,
            width: 200.0,
            height: 150.0,
            radius: 4.0,
            fill: Some("#faf0e6".into()),
            stroke: Some("#8b7355".into()),
            stroke_width: 3.0,
            opacity: 1.0,
        },
        // Mini mountain
        DrawCommand::FillPath {
            vertices: vec![
                Point::new(460.0, 490.0, 1.0),
                Point::new(520.0, 370.0, 1.0),
                Point::new(580.0, 490.0, 1.0),
            ],
            color: "#4a7c59".into(),
            opacity: 0.7,
        },
        DrawCommand::FillPath {
            vertices: vec![
                Point::new(530.0, 490.0, 1.0),
                Point::new(600.0, 390.0, 1.0),
                Point::new(640.0, 490.0, 1.0),
            ],
            color: "#6b9e7a".into(),
            opacity: 0.6,
        },
        // Sun
        DrawCommand::Ellipse {
            cx: 610.0,
            cy: 375.0,
            rx: 15.0,
            ry: 15.0,
            fill: Some("#ffcc00".into()),
            stroke: None,
            stroke_width: 0.0,
            opacity: 0.8,
        },
        // Tada text
        DrawCommand::Text {
            x: 480.0,
            y: 540.0,
            text: "Masterpiece!".into(),
            font_size: 20.0,
            color: "#e94560".into(),
            font_weight: "bold".into(),
            align: "left".into(),
            opacity: 1.0,
        },
    ])
    .unwrap();

    save(&c, "scene_comic");
}

// ============================================================================
// Scene 4: Chinese ink wash landscape
// ============================================================================
#[test]
fn scene_ink_wash() {
    let mut c = Canvas::new(800, 600, 72, Some("#f5f0e8")).unwrap();

    // Paper grain
    c.apply_commands(&[
        DrawCommand::SetPaperGrain {
            grain: PaperGrainType::Medium,
            intensity: 0.4,
        },
        DrawCommand::LayerCreate {
            name: "mountains_far".into(),
            opacity: 0.5,
        },
    ])
    .unwrap();

    // Far mountains — light washes
    for i in 0..5 {
        let cx = 100.0 + i as f32 * 150.0;
        let peak_y = 180.0 + (i as f32 * 1.7).sin() * 40.0;
        let mut b = brush(40.0, "#4a4a5a");
        b.hardness = 0.2;
        b.opacity = 0.3;
        b.wetness = 0.3;
        b.texture = BrushTexture::Charcoal;
        let points: Vec<Point> = (0..25)
            .map(|j| {
                let t = j as f32 / 24.0;
                let x = cx - 80.0 + t * 160.0;
                let mountain_shape = -(t * 2.0 - 1.0).powi(2) + 1.0;
                let y = 350.0 - mountain_shape * (350.0 - peak_y);
                Point::new(x, y, 0.3 + 0.4 * mountain_shape)
            })
            .collect();
        c.apply_commands(&[DrawCommand::Stroke { points, brush: b }])
            .unwrap();
    }

    // Diffuse the far mountains
    c.apply_commands(&[DrawCommand::Diffuse {
        steps: 8,
        strength: 0.4,
    }])
    .unwrap();

    // Near mountains — darker, more defined
    c.apply_commands(&[DrawCommand::LayerCreate {
        name: "mountains_near".into(),
        opacity: 0.8,
    }])
    .unwrap();

    // Left mountain
    let mut b = brush(30.0, "#2a2a3a");
    b.hardness = 0.4;
    b.texture = BrushTexture::Charcoal;
    b.position_jitter = 0.15;
    let points: Vec<Point> = (0..40)
        .map(|i| {
            let t = i as f32 / 39.0;
            let x = 50.0 + t * 300.0;
            let shape = -(t * 2.0 - 0.6).powi(2) + 1.0;
            let y = 450.0 - shape.max(0.0) * 250.0;
            Point::new(x, y, 0.4 + 0.6 * shape.max(0.0))
        })
        .collect();
    c.apply_commands(&[DrawCommand::Stroke {
        points,
        brush: b.clone(),
    }])
    .unwrap();

    // Right mountain
    let points: Vec<Point> = (0..35)
        .map(|i| {
            let t = i as f32 / 34.0;
            let x = 450.0 + t * 300.0;
            let shape = -(t * 2.0 - 0.5).powi(2) + 1.0;
            let y = 420.0 - shape.max(0.0) * 200.0;
            Point::new(x, y, 0.3 + 0.5 * shape.max(0.0))
        })
        .collect();
    c.apply_commands(&[DrawCommand::Stroke { points, brush: b }])
        .unwrap();

    // Texture on near mountains
    c.apply_commands(&[DrawCommand::Diffuse {
        steps: 3,
        strength: 0.2,
    }])
    .unwrap();

    // Water — horizontal strokes
    c.apply_commands(&[DrawCommand::LayerCreate {
        name: "water".into(),
        opacity: 0.4,
    }])
    .unwrap();
    for i in 0..8 {
        let y = 460.0 + i as f32 * 18.0;
        let mut wb = brush(3.0, "#3a4a5a");
        wb.hardness = 0.3;
        wb.opacity = 0.3 - i as f32 * 0.02;
        let points: Vec<Point> = (0..50)
            .map(|j| {
                let t = j as f32 / 49.0;
                let x = 30.0 + t * 740.0;
                let wave = (t * 20.0 + i as f32).sin() * 2.0;
                Point::new(x, y + wave, 0.5 + 0.3 * (t * std::f32::consts::PI).sin())
            })
            .collect();
        c.apply_commands(&[DrawCommand::Stroke { points, brush: wb }])
            .unwrap();
    }

    // Pine tree (left foreground)
    c.apply_commands(&[DrawCommand::LayerCreate {
        name: "tree".into(),
        opacity: 1.0,
    }])
    .unwrap();
    // Trunk
    let mut tb = brush(6.0, "#2a1a0a");
    tb.hardness = 0.6;
    let trunk_points: Vec<Point> = (0..20)
        .map(|i| {
            let t = i as f32 / 19.0;
            let x = 100.0 + (t * 3.0).sin() * 3.0;
            let y = 500.0 - t * 200.0;
            Point::new(x, y, 0.8 - t * 0.3)
        })
        .collect();
    c.apply_commands(&[DrawCommand::Stroke {
        points: trunk_points,
        brush: tb,
    }])
    .unwrap();

    // Foliage clusters
    for &(fx, fy, r) in &[
        (90.0, 320.0, 30.0),
        (110.0, 280.0, 25.0),
        (95.0, 350.0, 28.0),
        (80.0, 360.0, 20.0),
        (115.0, 340.0, 22.0),
    ] {
        let mut fb = brush(12.0, "#1a2a1a");
        fb.hardness = 0.3;
        fb.texture = BrushTexture::Bristle;
        fb.opacity = 0.7;
        c.apply_commands(&[DrawCommand::Scatter {
            cx: fx,
            cy: fy,
            rx: r,
            ry: r * 0.7,
            count: 30,
            brush: fb,
            seed: (fx * fy) as u32,
        }])
        .unwrap();
    }

    // Small boat on water
    c.apply_commands(&[
        DrawCommand::LayerCreate {
            name: "boat".into(),
            opacity: 0.9,
        },
        DrawCommand::Stroke {
            points: vec![
                Point::new(500.0, 480.0, 0.8),
                Point::new(520.0, 475.0, 1.0),
                Point::new(560.0, 475.0, 1.0),
                Point::new(580.0, 480.0, 0.8),
            ],
            brush: brush(3.0, "#2a1a0a"),
        },
        // Person on boat
        DrawCommand::Line {
            x1: 540.0,
            y1: 475.0,
            x2: 540.0,
            y2: 455.0,
            width: 2.0,
            color: "#2a1a0a".into(),
            opacity: 0.8,
        },
        // Fishing rod
        DrawCommand::Stroke {
            points: vec![
                Point::new(540.0, 455.0, 1.0),
                Point::new(560.0, 445.0, 0.6),
                Point::new(580.0, 460.0, 0.3),
            ],
            brush: brush(1.5, "#2a1a0a"),
        },
    ])
    .unwrap();

    // Seal stamp (red)
    c.apply_commands(&[
        DrawCommand::LayerCreate {
            name: "seal".into(),
            opacity: 0.85,
        },
        DrawCommand::Rect {
            x: 700.0,
            y: 500.0,
            width: 40.0,
            height: 40.0,
            radius: 2.0,
            fill: Some("#cc3333".into()),
            stroke: None,
            stroke_width: 0.0,
            opacity: 1.0,
        },
    ])
    .unwrap();

    save(&c, "scene_ink_wash");
}

// ============================================================================
// Scene 5: Oil painting still life — fruit bowl
// ============================================================================
#[test]
fn scene_oil_painting() {
    let mut c = Canvas::new(700, 550, 72, Some("#3a3028")).unwrap();

    // Background — warm dark gradient
    c.apply_commands(&[
        DrawCommand::LayerCreate {
            name: "bg".into(),
            opacity: 1.0,
        },
        DrawCommand::Gradient {
            gradient_type: "radial".into(),
            x1: 350.0,
            y1: 200.0,
            x2: 0.0,
            y2: 0.0,
            radius: 400.0,
            color_start: "#5a4838".into(),
            color_end: "#2a2018".into(),
            opacity: 0.8,
        },
    ])
    .unwrap();

    // Table surface
    c.apply_commands(&[
        DrawCommand::LayerCreate {
            name: "table".into(),
            opacity: 1.0,
        },
        DrawCommand::FillPath {
            vertices: vec![
                Point::new(0.0, 380.0, 1.0),
                Point::new(700.0, 380.0, 1.0),
                Point::new(700.0, 550.0, 1.0),
                Point::new(0.0, 550.0, 1.0),
            ],
            color: "#5c4a38".into(),
            opacity: 0.9,
        },
    ])
    .unwrap();

    // Table cloth highlight strokes
    c.apply_commands(&[DrawCommand::LayerCreate {
        name: "cloth".into(),
        opacity: 0.4,
    }])
    .unwrap();
    for i in 0..6 {
        let y = 390.0 + i as f32 * 25.0;
        let mut cb = brush(20.0, "#7a6a58");
        cb.hardness = 0.15;
        cb.texture = BrushTexture::Bristle;
        cb.position_jitter = 0.2;
        let points: Vec<Point> = (0..30)
            .map(|j| {
                let t = j as f32 / 29.0;
                Point::new(50.0 + t * 600.0, y + (t * 10.0).sin() * 3.0, 0.5)
            })
            .collect();
        c.apply_commands(&[DrawCommand::Stroke { points, brush: cb }])
            .unwrap();
    }

    // Bowl
    c.apply_commands(&[
        DrawCommand::LayerCreate {
            name: "bowl".into(),
            opacity: 1.0,
        },
        DrawCommand::Ellipse {
            cx: 350.0,
            cy: 380.0,
            rx: 130.0,
            ry: 30.0,
            fill: Some("#8b7355".into()),
            stroke: Some("#6b5335".into()),
            stroke_width: 2.0,
            opacity: 0.9,
        },
        // Bowl body (half ellipse represented as a fill_path)
        DrawCommand::FillPath {
            vertices: {
                let mut v = Vec::new();
                for i in 0..30 {
                    let t = i as f32 / 29.0;
                    let angle = std::f32::consts::PI * t;
                    let x = 350.0 + 130.0 * angle.cos();
                    let y = 380.0 + 80.0 * angle.sin();
                    v.push(Point::new(x, y, 1.0));
                }
                v
            },
            color: "#7a6048".into(),
            opacity: 0.85,
        },
    ])
    .unwrap();

    // Fruits — layered thick strokes to simulate oil paint texture
    c.apply_commands(&[DrawCommand::LayerCreate {
        name: "fruits".into(),
        opacity: 1.0,
    }])
    .unwrap();

    // Apple (red) — built from scatter + strokes
    let apple_cx = 310.0;
    let apple_cy = 355.0;
    let mut ab = brush(15.0, "#8b1a1a");
    ab.hardness = 0.4;
    ab.texture = BrushTexture::Bristle;
    ab.wetness = 0.2;
    c.apply_commands(&[DrawCommand::Scatter {
        cx: apple_cx,
        cy: apple_cy,
        rx: 35.0,
        ry: 30.0,
        count: 80,
        brush: ab.clone(),
        seed: 42,
    }])
    .unwrap();
    // Apple highlight
    ab.color = "#cc3333".into();
    ab.size = 10.0;
    ab.opacity = 0.7;
    c.apply_commands(&[DrawCommand::Scatter {
        cx: apple_cx - 8.0,
        cy: apple_cy - 10.0,
        rx: 20.0,
        ry: 15.0,
        count: 40,
        brush: ab.clone(),
        seed: 43,
    }])
    .unwrap();
    // Apple shine
    ab.color = "#ee6666".into();
    ab.size = 6.0;
    ab.opacity = 0.5;
    c.apply_commands(&[DrawCommand::Scatter {
        cx: apple_cx - 12.0,
        cy: apple_cy - 15.0,
        rx: 10.0,
        ry: 8.0,
        count: 15,
        brush: ab,
        seed: 44,
    }])
    .unwrap();

    // Orange
    let or_cx = 380.0;
    let or_cy = 348.0;
    let mut ob = brush(14.0, "#cc7722");
    ob.hardness = 0.35;
    ob.texture = BrushTexture::Bristle;
    ob.wetness = 0.15;
    c.apply_commands(&[DrawCommand::Scatter {
        cx: or_cx,
        cy: or_cy,
        rx: 32.0,
        ry: 28.0,
        count: 75,
        brush: ob.clone(),
        seed: 55,
    }])
    .unwrap();
    ob.color = "#ee9933".into();
    ob.size = 8.0;
    ob.opacity = 0.6;
    c.apply_commands(&[DrawCommand::Scatter {
        cx: or_cx - 5.0,
        cy: or_cy - 8.0,
        rx: 18.0,
        ry: 14.0,
        count: 35,
        brush: ob,
        seed: 56,
    }])
    .unwrap();

    // Green pear
    let pr_cx = 280.0;
    let pr_cy = 345.0;
    let mut pb = brush(12.0, "#3a6a2a");
    pb.hardness = 0.35;
    pb.texture = BrushTexture::Bristle;
    pb.wetness = 0.2;
    // Pear body (bottom wider, top narrower)
    c.apply_commands(&[
        DrawCommand::Scatter {
            cx: pr_cx,
            cy: pr_cy + 5.0,
            rx: 25.0,
            ry: 22.0,
            count: 60,
            brush: pb.clone(),
            seed: 66,
        },
        DrawCommand::Scatter {
            cx: pr_cx,
            cy: pr_cy - 15.0,
            rx: 18.0,
            ry: 15.0,
            count: 40,
            brush: pb.clone(),
            seed: 67,
        },
    ])
    .unwrap();
    pb.color = "#5a9a4a".into();
    pb.size = 7.0;
    pb.opacity = 0.5;
    c.apply_commands(&[DrawCommand::Scatter {
        cx: pr_cx - 5.0,
        cy: pr_cy - 5.0,
        rx: 12.0,
        ry: 10.0,
        count: 20,
        brush: pb,
        seed: 68,
    }])
    .unwrap();

    // Grapes cluster (small purple dots)
    c.apply_commands(&[DrawCommand::LayerCreate {
        name: "grapes".into(),
        opacity: 1.0,
    }])
    .unwrap();
    let mut gb = brush(8.0, "#4a2060");
    gb.hardness = 0.5;
    gb.texture = BrushTexture::Bristle;
    for &(gx, gy) in &[
        (420.0, 350.0),
        (430.0, 342.0),
        (440.0, 350.0),
        (415.0, 358.0),
        (425.0, 358.0),
        (435.0, 358.0),
        (445.0, 358.0),
        (420.0, 366.0),
        (430.0, 366.0),
        (440.0, 366.0),
    ] {
        c.apply_commands(&[DrawCommand::Ellipse {
            cx: gx,
            cy: gy,
            rx: 7.0,
            ry: 7.0,
            fill: Some("#5a3070".into()),
            stroke: None,
            stroke_width: 0.0,
            opacity: 0.9,
        }])
        .unwrap();
        // Grape highlight
        c.apply_commands(&[DrawCommand::Ellipse {
            cx: gx - 2.0,
            cy: gy - 2.0,
            rx: 2.5,
            ry: 2.5,
            fill: Some("#8a60a0".into()),
            stroke: None,
            stroke_width: 0.0,
            opacity: 0.5,
        }])
        .unwrap();
    }

    // Light source highlight effect
    c.apply_commands(&[
        DrawCommand::LayerCreate {
            name: "light".into(),
            opacity: 0.15,
        },
        DrawCommand::Gradient {
            gradient_type: "radial".into(),
            x1: 250.0,
            y1: 150.0,
            x2: 0.0,
            y2: 0.0,
            radius: 300.0,
            color_start: "#ffffcc".into(),
            color_end: "#000000".into(),
            opacity: 1.0,
        },
    ])
    .unwrap();

    save(&c, "scene_oil_painting");
}
