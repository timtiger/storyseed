use storyseed_core::{review::Correction, Canvas, DrawCommand, ExportFormat, GraphiteFeather, GraphiteTexture, Point};

fn mark(xs: &[f32], pressure: f32, side: bool, grain: f32) -> DrawCommand {
    DrawCommand::Graphite {
        points: xs.iter().map(|&x| Point::new(x, 36., pressure)).collect(),
        radius: 12.,
        color: "#242426".into(),
        opacity: 1.,
        softness: 0.65,
        grain,
        side,
        refined: true,
        buildup: false,
        tooth: None,
        flat: false,
        imprint: false,
        fine: false,
        feather: GraphiteFeather::default(),
        texture: GraphiteTexture::Standard,
    }
}

fn draw(cmd: DrawCommand) -> Canvas {
    let mut c = Canvas::new(160, 72, 72, None).unwrap();
    c.apply_group(&[cmd]).unwrap();
    c
}

#[test]
#[ignore = "large export smoke test, run separately with several GiB free"]
fn graphite_large_png_supersampling() {
    for (w, h, factor) in [(3840, 2160, 4), (7680, 4320, 2)] {
        let mut c = Canvas::new(w, h, 72, None).unwrap();
        let x = w - 100;
        let mut cmd = mark(&[x as f32 - 70., x as f32 + 70.], 0.75, false, 0.3);
        if let DrawCommand::Graphite { tooth, texture, points, .. } = &mut cmd {
            *tooth = Some(0.75);
            *texture = GraphiteTexture::Sketch;
            for p in points {
                p.y = (h - 100) as f32;
            }
        }
        c.apply_group(&[cmd]).unwrap();
        let png = c.encode_with_supersampling(ExportFormat::Png, None, Some(factor)).unwrap();
        let image = image::load_from_memory(&png).unwrap().into_rgba8();
        assert_eq!(image.dimensions(), (w, h));
        assert!(image.get_pixel(x, h - 100)[3] > 0);
        assert_eq!(image.get_pixel(0, 0)[3], 0);
        assert_eq!(c.command_history().len(), 1);
    }
}

fn hairline(fine_tip: bool, grain_strength: f32) -> DrawCommand {
    let mut cmd = mark(&[5., 155.], 0.25, false, grain_strength);
    if let DrawCommand::Graphite {
        fine,
        radius,
        tooth,
        softness,
        ..
    } = &mut cmd
    {
        *fine = fine_tip;
        *radius = 0.72;
        *tooth = Some(0.75);
        *softness = 0.83;
    }
    cmd
}

#[test]
fn graphite_group_preflights_all_marks_before_mutating_paper_or_history() {
    let first = hairline(true, 0.8);
    let second = mark(&[5., 95.], 0.9, true, 0.6);
    let mut c = draw(first.clone());
    let original = c.render();
    let rev = c.revision;
    c.apply_group(std::slice::from_ref(&second)).unwrap();
    let after = c.render();
    c.undo(1).unwrap();
    let mut bad_color = first.clone();
    if let DrawCommand::Graphite { color, .. } = &mut bad_color {
        *color = "#zzzzzz".into();
    }
    for invalid in [
        bad_color,
        mark(&[45., 161.], 0.9, false, 0.2),
        hairline(true, 1.5),
    ] {
        assert!(c.apply_group(&[second.clone(), invalid]).is_err());
        assert_eq!(c.revision, rev);
        assert_eq!(c.command_history().len(), 1);
        assert_eq!(c.render(), original);
    }
    c.redo(1).unwrap();
    assert_eq!(c.render(), after);
    c.undo(1).unwrap();
    let mut reference = draw(first.clone());
    assert!(c
        .apply_group(&[first.clone(), mark(&[], 0.3, false, 0.1)])
        .is_err());
    for canvas in [&mut reference, &mut c] {
        canvas.apply_group(std::slice::from_ref(&first)).unwrap();
    }
    c.redo(1).unwrap();
    assert_eq!(c.render(), reference.render());
}

#[test]
fn graphite_feather_preserves_centres_and_fades_edges_across_tips() {
    for (side, flat, fine) in [(false, false, false), (true, false, false),
                               (true, true, false), (false, false, true)] {
        let mut cmd = mark(&[20., 140.], 1., side, 0.);
        if let DrawCommand::Graphite { flat: f, fine: n, tooth, points, .. } = &mut cmd {
            *f = flat;
            *n = fine;
            *tooth = Some(0.75);
            for p in points { p.y = 36.5; }
        }
        let samples = |amount| {
            let mut copy = cmd.clone();
            if let DrawCommand::Graphite { feather, .. } = &mut copy {
                *feather = GraphiteFeather::Uniform(amount);
            }
            let pixels = alpha(&draw(copy));
            [36, 41, 45, 49].map(|row| pixels[row * 160 + 80])
        };
        let (hard, half, soft) = (samples(0.), samples(0.5), samples(1.));
        assert_eq!(hard[0], soft[0]);
        assert_eq!(hard[1], half[1]);
        assert!(hard[2] > half[2] && half[2] > soft[2]);
        assert_eq!(soft[3], 0);
    }
}

#[test]
fn graphite_edges_follow_travel_and_preserve_uniform_samples() {
    let render = |xs: &[f32], feather| {
        let mut stroke = mark(xs, 1., false, 0.);
        if let DrawCommand::Graphite { feather: f, .. } = &mut stroke { *f = feather; }
        alpha(&draw(stroke))
    };
    let forward = [20., 80., 140.];
    let hard = render(&forward, GraphiteFeather::Uniform(0.));
    let soft = render(&forward, GraphiteFeather::Uniform(1.));
    let mix = render(&forward, GraphiteFeather::Sides([0., 1.]));
    assert_eq!(mix, render(&[140., 80., 20.], GraphiteFeather::Sides([1., 0.])));
    assert_eq!(soft, render(&forward, GraphiteFeather::Sides([1., 1.])));
    for y in 0..72 {
        let source = if y < 36 { &hard } else { &soft };
        for x in 20..140 {
            let i = y * 160 + x;
            assert_eq!(mix[i], source[i]);
        }
    }
    // Behind the start point the two halves should meet without a step.
    for x in 9..20 {
        assert!(mix[35 * 160 + x].abs_diff(mix[36 * 160 + x]) < 24);
    }
}

#[test]
fn outside_of_a_sharp_turn_keeps_its_edge() {
    // The two segment normals disagree on part of the 135-degree corner.
    let make = |feather| {
        let mut cmd = mark(&[25., 80., 60.], 1., false, 0.);
        if let DrawCommand::Graphite { feather: f, points, .. } = &mut cmd {
            *f = feather;
            points[2].y = 56.;
        }
        cmd
    };
    let soft = alpha(&draw(make(GraphiteFeather::Uniform(1.))));
    let mut c = draw(make(GraphiteFeather::Sides([1., 0.])));
    let mixed = alpha(&c);
    for y in 25..44 {
        for x in 80..92 {
            if y - 36_i32 <= x - 80 {
                let i = (y * 160 + x) as usize;
                assert_eq!(mixed[i], soft[i], "corner {x} {y}");
            }
        }
    }
    let saved = Canvas::from_project_bytes(&c.to_project_bytes().unwrap()).unwrap();
    assert_eq!(saved.render(), c.render());
    let export = |page: &Canvas| page.encode_with_supersampling(ExportFormat::Png, None, Some(2)).unwrap();
    assert_ne!(export(&c), export(&draw(make(GraphiteFeather::Uniform(1.)))));
    c.undo(1).unwrap();
    c.redo(1).unwrap();
    assert_eq!(c.render(), saved.render());
}

#[test]
fn graphite_feather_round_trips_and_rejects_bad_groups() {
    let cmd = mark(&[10., 145.], 0.8, false, 0.2);
    let mut legacy = serde_json::to_value(&cmd).unwrap();
    legacy.as_object_mut().unwrap().remove("feather");
    let old = draw(serde_json::from_value(legacy).unwrap());
    assert_eq!(old.render(), draw(cmd.clone()).render());
    let mut c = Canvas::new(160, 72, 72, None).unwrap();
    let blank = c.render();
    let mut soft = cmd.clone();
    for value in [-0.01, 1.01, f32::NAN, 0.9] {
        if let DrawCommand::Graphite { feather, .. } = &mut soft { *feather = GraphiteFeather::Uniform(value); }
        if value != 0.9 {
            assert!(c.apply_group(&[cmd.clone(), soft.clone()]).is_err());
            assert_eq!(blank, c.render());
        }
    }
    c.apply_group(&[soft]).unwrap();
    let saved = Canvas::from_project_bytes(&c.to_project_bytes().unwrap()).unwrap();
    let export = |page: &Canvas| page.encode_with_supersampling(ExportFormat::Png, None, Some(2)).unwrap();
    assert_ne!(export(&old), export(&saved));
    assert_eq!(saved.render(), c.render());
    c.undo(1).unwrap();
    assert_eq!(c.render(), blank);
    c.redo(1).unwrap();
    assert_eq!(saved.render(), c.render());
}

#[test]
fn graphite_batch_reuses_pixels_and_preserves_paper_boundaries() {
    let pencil = hairline(true, 0.9);
    let mut dry = mark(&[40., 80.], 0.5, true, 0.8);
    if let DrawCommand::Graphite { opacity, .. } = &mut dry {
        *opacity = 0.;
    }
    let group = [pencil.clone(), dry, pencil.clone(), pencil.clone()];
    let mut c = draw(pencil.clone());
    let original = c.render();
    let address = c.layers[0].pixels.as_ptr();
    c.apply_group(&group).unwrap();
    assert_eq!(address, c.layers[0].pixels.as_ptr());
    let mut reference = draw(pencil);
    reference.apply_commands(&group).unwrap();
    assert_eq!(c.render(), reference.render());
    c.undo(1).unwrap();
    assert_eq!(c.render(), original);
    c.redo(1).unwrap();
    assert_eq!(c.render(), reference.render());
}

#[test]
fn multi_step_history_crosses_graphite_layers_and_local_edits() {
    let pencil = hairline(true, 0.6);
    let mut c = draw(mark(&[20., 140.], 0.6, true, 0.7));
    let initial = c.render();
    let rev = c.revision;
    c.apply_group(&[pencil.clone(), pencil.clone()]).unwrap();
    c.review_paint(
        0..1,
        Correction {
            target: Some([40., 6., 120., 26.]),
            ..Default::default()
        },
        true,
    )
    .unwrap();
    let edited = c.render();
    c.apply_group(&[
        DrawCommand::LayerCreate {
            name: "ink".into(),
            opacity: 0.75,
        },
        pencil.clone(),
    ])
    .unwrap();
    c.apply_commands(&[pencil.clone(), pencil]).unwrap();
    let finished = c.render();
    assert_ne!(finished, edited);
    c.undo(5).unwrap();
    assert_eq!(c.revision, rev);
    assert_eq!(c.active_layer, "base");
    assert_eq!(c.render(), initial);
    c.redo(2).unwrap();
    assert_eq!(c.render(), edited);
    c.redo(50).unwrap();
    assert_eq!(c.active_layer, "ink");
    assert_eq!(c.revision, rev + 5);
    assert_eq!(c.render(), finished);
}

#[test]
fn graphite_history_limit_keeps_truncated_prefix_and_discards_redo_on_branch() {
    let mut c = Canvas::new(160, 72, 72, None).unwrap();
    let pencil = hairline(true, 0.8);
    for _ in 0..105 {
        c.apply_group(&[pencil.clone(), pencil.clone()]).unwrap();
    }
    let finished = c.render();
    c.undo(200).unwrap();
    assert_eq!(c.command_history().len(), 10);
    c.redo(200).unwrap();
    assert_eq!(c.command_history().len(), 210);
    assert_eq!(c.render(), finished);
    c.undo(99).unwrap();
    c.apply_commands(&[pencil]).unwrap();
    c.redo(200).unwrap();
    assert_eq!(c.command_history().len(), 13);
}

#[test]
fn fine_preserves_grain_free_coverage_and_pen_lifts() {
    assert_eq!(
        draw(hairline(false, 0.)).render(),
        draw(hairline(true, 0.)).render()
    );
    let mut cmd = hairline(true, 1.);
    if let DrawCommand::Graphite { points, .. } = &mut cmd {
        *points = vec![
            Point::new(5., 36., 0.8),
            Point::new(53., 36., 0.),
            Point::new(108., 36., 0.),
            Point::new(155., 36., 0.8),
        ];
    }
    let values = alpha(&draw(cmd));
    for row in values.chunks_exact(160) {
        assert!(row[54..108].iter().all(|&a| a == 0));
    }
    assert!(values[36 * 160 + 8] > 0 && values[36 * 160 + 150] > 0);
}

#[test]
fn fine_reduces_variation_without_flattening_the_paper() {
    let profile = |fine| {
        let pixels = alpha(&draw(hairline(fine, 0.9)));
        pixels[36 * 160 + 10..36 * 160 + 150].to_vec()
    };
    let before = profile(false);
    let after = profile(true);
    let range = |v: &[u8]| v.iter().max().unwrap() - v.iter().min().unwrap();
    assert!(range(&after) > 5 && range(&after) < range(&before));
    assert!(after.iter().min() > before.iter().min());
    let total = |v: &[u8]| v.iter().map(|&a| a as u32).sum::<u32>();
    assert!(total(&after).abs_diff(total(&before)) < total(&before) / 5);
}

#[test]
fn fine_replays_scales_and_keeps_old_projects_compatible() {
    let old = serde_json::to_value(hairline(false, 0.75)).unwrap();
    assert!(old.get("fine").is_none());
    let legacy = draw(serde_json::from_value(old).unwrap());
    assert_eq!(legacy.render(), draw(hairline(false, 0.75)).render());
    let page = draw(hairline(true, 0.75));
    let saved = Canvas::from_project_bytes(&page.to_project_bytes().unwrap()).unwrap();
    assert_eq!(saved.render(), page.render());
    for factor in [2, 4] {
        let export = |c: &Canvas| {
            c.encode_with_supersampling(ExportFormat::Png, None, Some(factor))
                .unwrap()
        };
        assert_eq!(export(&page), export(&saved));
        assert_ne!(export(&page), export(&legacy));
    }
}

#[test]
fn incompatible_fine_tips_fail_without_drawing() {
    for fallback in [false, true] {
        let mut cmd = hairline(true, 0.75);
        if let DrawCommand::Graphite {
            side,
            refined,
            tooth,
            ..
        } = &mut cmd
        {
            *side = fallback;
            *refined = fallback;
            *tooth = None;
        }
        let mut c = Canvas::new(160, 72, 72, None).unwrap();
        assert!(c.apply_group(&[cmd]).is_err());
        assert_eq!(c.command_count(), 0);
    }
}

fn rub(mut cmd: DrawCommand) -> DrawCommand {
    if let DrawCommand::Graphite { buildup, .. } = &mut cmd {
        *buildup = true;
    }
    cmd
}

fn sketch(mut cmd: DrawCommand) -> DrawCommand {
    if let DrawCommand::Graphite { texture, .. } = &mut cmd {
        *texture = GraphiteTexture::Sketch;
    }
    cmd
}

#[test]
fn sketch_changes_texture_only_inside_the_contact_patch() {
    for flat in [true, false] {
        let line = |grain| broad(&[12., 145.], flat, grain, 0.75);
        assert_eq!(draw(line(0.)).render(), draw(sketch(line(0.))).render());
        let plain = alpha(&draw(line(0.)));
        let textured = alpha(&draw(sketch(line(0.65))));
        assert_ne!(textured, alpha(&draw(line(0.65))));
        for (a, b) in plain.iter().zip(&textured) {
            if *a == 0 {
                assert!(*b <= 1);
            }
        }
    }
}

#[test]
fn sketch_serializes_and_survives_rescaling_and_replay() {
    let base = broad(&[10., 150., 10.], true, 0.5, 0.75);
    let old = serde_json::to_value(&base).unwrap();
    assert!(old.get("sketch").is_none());
    let legacy = draw(serde_json::from_value(old).unwrap());
    assert_eq!(legacy.render(), draw(base.clone()).render());
    let page = draw(sketch(base));
    let saved = Canvas::from_project_bytes(&page.to_project_bytes().unwrap()).unwrap();
    assert_eq!(page.render(), saved.render());
    for factor in [2, 4] {
        let export = |c: &Canvas| {
            c.encode_with_supersampling(ExportFormat::Png, None, Some(factor))
                .unwrap()
        };
        assert_eq!(export(&page), export(&saved));
        assert_ne!(export(&page), export(&legacy));
    }
}

#[test]
fn legacy_sketch_boolean_and_named_texture_agree() {
    let base = broad(&[10., 150., 10.], true, 0.5, 0.75);
    for enabled in [false, true] {
        let mut old = serde_json::to_value(&base).unwrap();
        old["sketch"] = serde_json::json!(enabled);
        let cmd: DrawCommand = serde_json::from_value(old).unwrap();
        let expected = if enabled { sketch(base.clone()) } else { base.clone() };
        assert_eq!(draw(cmd).render(), draw(expected).render());
    }
}

fn textured(mut cmd: DrawCommand) -> DrawCommand {
    if let DrawCommand::Graphite { texture, .. } = &mut cmd {
        *texture = GraphiteTexture::Textured;
    }
    cmd
}

#[test]
fn settling_preserves_light_contacts_hard_leads_and_untextured_marks() {
    for (pressure, softness, grain) in [(0.12, 1., 0.9), (0.9, -0.15, 0.6), (1., 0.8, 0.)] {
        let cmd = shade(pressure, softness, grain, 4);
        let expected = draw(textured(cmd.clone()));
        let actual = draw(cmd);
        assert_eq!(expected.render(), actual.render());
    }
}

fn shade(pressure: f32, grade: f32, grain: f32, passes: usize) -> DrawCommand {
    let xs: Vec<_> = [12., 148.].into_iter().cycle().take(passes + 1).collect();
    let mut cmd = broad(&xs, true, grain, 0.75);
    if let DrawCommand::Graphite { texture, softness, points, .. } = &mut cmd {
        *texture = GraphiteTexture::Layered;
        *softness = grade;
        for p in points {
            p.pressure = pressure;
        }
    }
    cmd
}

fn interior(c: &Canvas) -> (f64, f64) {
    let pixels = alpha(c);
    let samples: Vec<_> = pixels.chunks_exact(160).skip(33).take(6)
        .flat_map(|row| &row[30..130]).map(|&v| f64::from(v)).collect();
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    let variance = samples.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / samples.len() as f64;
    (mean, variance.sqrt())
}

fn stump(xs: &[f32], pressure: f32) -> DrawCommand {
    DrawCommand::GraphiteSmudge {
        points: xs.iter().map(|&x| Point::new(x, 36., pressure)).collect(),
        radius: 16.,
        opacity: 1.,
    }
}

fn stripe(softness: f32) -> DrawCommand {
    let mut cmd = shade(0.9, softness, 0., 1);
    if let DrawCommand::Graphite {
        points,
        radius,
        side,
        flat,
        ..
    } = &mut cmd
    {
        *points = vec![Point::new(80., 8., 0.9), Point::new(80., 64., 0.9)];
        *side = false;
        *flat = false;
        *radius = 5.;
    }
    cmd
}

fn lift(xs: &[f32], pressure: f32) -> DrawCommand {
    DrawCommand::GraphiteLift {
        points: xs.iter().map(|&x| Point::new(x, 36., pressure)).collect(),
        radius: 9.,
        opacity: 1.,
        passes: 1,
    }
}

#[test]
fn lift_pass_count_survives_history_and_supersampling() {
    let single = lift(&[12., 148.], 0.68);
    let mut legacy = serde_json::to_value(&single).unwrap();
    legacy.as_object_mut().unwrap().remove("passes");
    let old: DrawCommand = serde_json::from_value(legacy).unwrap();
    assert!(matches!(old, DrawCommand::GraphiteLift { passes: 1, .. }));
    let mut multi = single.clone();
    if let DrawCommand::GraphiteLift { passes, .. } = &mut multi {
        *passes = 4;
    }
    let mut c = draw(stripe(1.));
    let blank = c.render();
    let mut once = draw(stripe(1.));
    once.apply_group(&[old]).unwrap();
    c.apply_group(&[multi]).unwrap();
    let erased = c.render();
    assert!(alpha(&c)[36 * 160 + 80] < alpha(&once)[36 * 160 + 80]);
    let saved = Canvas::from_project_bytes(&c.to_project_bytes().unwrap()).unwrap();
    assert_eq!(saved.render(), erased);
    c.undo(1).unwrap();
    assert_eq!(c.render(), blank);
    c.redo(1).unwrap();
    assert_eq!(c.render(), erased);
    let export = |page: &Canvas| page.encode_with_supersampling(ExportFormat::Png, None, Some(2)).unwrap();
    assert_ne!(export(&once), export(&saved));
    for count in [0, 9] {
        let mut bad = single.clone();
        if let DrawCommand::GraphiteLift { passes, .. } = &mut bad {
            *passes = count;
        }
        assert!(c.apply_group(&[single.clone(), bad]).is_err());
        assert_eq!(c.render(), erased);
    }
}

#[test]
fn lift_preserves_tint_and_alpha_on_blank_and_painted_paper() {
    for tint in [None, Some("#f8ce7d")] {
        let mut c = Canvas::new(159, 73, 72, tint).unwrap();
        // Non-uniform ground across a tile boundary, including a clipped tile.
        c.apply_group(&[DrawCommand::FillPath {
            vertices: [(77., 0.), (159., 0.), (159., 73.), (77., 73.)]
                .map(|(x, y)| Point::new(x, y, 1.))
                .to_vec(),
            color: "#a83d62".into(),
            opacity: 0.7,
        }])
        .unwrap();
        let original = c.render();
        c.apply_group(&[shade(0.92, 1., 0., 1)]).unwrap();
        let ink = c.render();
        c.apply_group(&[lift(&[0., 159.], 1.)]).unwrap();
        let lifted = c.render();
        for x in [40, 76, 78, 96, 145] {
            let i = (36 * 159 + x) * 4;
            let distance = |p: &[u8]| {
                (i..i + 4)
                    .map(|j| p[j].abs_diff(original[j]) as u32)
                    .sum::<u32>()
            };
            if original[i + 3] == 0 {
                assert!(lifted[i + 3] < ink[i + 3]);
                assert_eq!(&lifted[i..i + 3], &ink[i..i + 3]);
            } else {
                assert!(distance(&lifted) * 2 < distance(&ink));
                assert!(lifted[i + 3] >= original[i + 3]);
            }
        }
        assert_eq!(&lifted[..27 * 159 * 4], &ink[..27 * 159 * 4]);
        let saved = Canvas::from_project_bytes(&c.to_project_bytes().unwrap()).unwrap();
        assert_eq!(saved.render(), lifted);
    }
}

#[test]
fn lift_requires_loose_graphite_in_the_current_run() {
    for setup in [
        vec![],
        vec![stripe(-0.15)],
        vec![
            stripe(1.),
            DrawCommand::LayerCreate {
                name: "top".into(),
                opacity: 1.,
            },
        ],
        vec![
            stripe(1.),
            DrawCommand::Fill {
                color: "#ff9933".into(),
                opacity: 0.85,
            },
        ],
    ] {
        let mut c = Canvas::new(160, 72, 72, None).unwrap();
        c.apply_group(&setup).unwrap();
        let before = c.render();
        c.apply_group(&[lift(&[0., 160.], 1.)]).unwrap();
        assert_eq!(c.render(), before);
    }
}

#[test]
fn lift_pressure_and_extra_passes_preserve_monotonicity() {
    let mut last = 256;
    for pressure in [0., 0.25, 0.55, 0.9] {
        let mut c = draw(stripe(1.));
        let mut dense = draw(stripe(1.));
        let before = alpha(&c);
        c.apply_group(&[lift(&[0., 160.], pressure)]).unwrap();
        dense
            .apply_group(&[lift(&[0., 40., 80., 120., 160., 80., 0.], pressure)])
            .unwrap();
        assert_eq!(alpha(&c), alpha(&dense));
        let now = alpha(&c)[36 * 160 + 80] as usize;
        assert!(now < last);
        last = now;
        if pressure == 0. {
            assert_eq!(before, alpha(&c));
        } else {
            c.apply_group(&[lift(&[0., 160.], pressure)]).unwrap();
            assert!((alpha(&c)[36 * 160 + 80] as usize) < now);
        }
    }
}

#[test]
fn lift_after_smudging_is_atomic_and_replays() {
    let mut c = draw(stripe(1.));
    let before = c.render();
    assert!(c
        .apply_group(&[lift(&[0., 160.], 1.), lift(&[0., 165.], 1.)])
        .is_err());
    assert_eq!(before, c.render());
    c.apply_group(&[stump(&[0., 160.], 1.), lift(&[0., 160.], 0.7)])
        .unwrap();
    let after = c.render();
    c.undo(1).unwrap();
    assert_eq!(before, c.render());
    c.redo(1).unwrap();
    assert_eq!(after, c.render());
    let mut saved = Canvas::from_project_bytes(&c.to_project_bytes().unwrap()).unwrap();
    for page in [&mut c, &mut saved] {
        page.apply_group(&[lift(&[0., 160.], 0.7), stripe(0.35)])
            .unwrap();
    }
    let export = |page: &Canvas| {
        page.encode_with_supersampling(ExportFormat::Png, None, Some(2))
            .unwrap()
    };
    assert_eq!(export(&c), export(&saved));
    assert_eq!(saved.render(), c.render());
}

#[test]
fn stump_carries_alpha_forward_without_adding_lead() {
    let base = draw(stripe(1.));
    let pixels = alpha(&base);
    let mass = |p: &[u8]| p.iter().map(|&x| u64::from(x)).sum::<u64>();
    let mut last = 0;
    for load in [0.25, 0.6, 1.] {
        let mut c = draw(stripe(1.));
        c.apply_group(&[stump(&[20., 140.], load)]).unwrap();
        let moved = alpha(&c);
        assert_eq!(mass(&pixels), mass(&moved));
        let band = &moved[36 * 160..37 * 160];
        assert_eq!(mass(&band[..74]), 0);
        let tail = mass(&band[86..]);
        assert!(tail > last);
        last = tail;
        assert_eq!(&moved[..20 * 160], &pixels[..20 * 160]);
        let mut reverse = draw(stripe(1.));
        reverse.apply_group(&[stump(&[140., 20.], load)]).unwrap();
        let mut mirrored = alpha(&reverse);
        for row in mirrored.chunks_exact_mut(160) {
            row.reverse();
        }
        let difference = mirrored
            .iter()
            .zip(&moved)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap();
        assert!(difference <= 1, "mirror difference {difference}");
    }
}

#[test]
fn stump_is_stable_with_more_knots_and_clips_at_the_edge() {
    let mut a = draw(stripe(1.));
    let mut b = draw(stripe(1.));
    let xs: Vec<_> = (0..=160).map(|i| i as f32).collect();
    a.apply_group(&[stump(&[0., 160.], 1.)]).unwrap();
    b.apply_group(&[stump(&xs, 1.)]).unwrap();
    let error: usize = alpha(&a)
        .iter()
        .zip(alpha(&b))
        .map(|(x, y)| x.abs_diff(y) as usize)
        .sum();
    assert!(error <= 8, "accumulated resampling difference {error}");
    let mut edge = stump(&[0., 160.], 1.);
    if let DrawCommand::GraphiteSmudge { points, radius, .. } = &mut edge {
        points[0].y = 0.;
        points[1].y = 72.;
        *radius = 190.;
    }
    let sum = |c: &Canvas| alpha(c).iter().map(|&a| u64::from(a)).sum::<u64>();
    let before = sum(&a);
    a.apply_group(&[edge]).unwrap();
    assert_eq!(before, sum(&a));
    assert_ne!(a.render(), b.render());
}

#[test]
fn stump_needs_loose_graphite_and_contact_on_the_selected_layer() {
    for base in [
        vec![],
        vec![stripe(-0.15)],
        vec![
            stripe(1.),
            DrawCommand::LayerCreate {
                name: "empty".into(),
                opacity: 1.,
            },
            DrawCommand::LayerSelect {
                layer: "empty".into(),
            },
        ],
    ] {
        let mut c = Canvas::new(160, 72, 72, Some("#ffffff")).unwrap();
        c.apply_group(&base).unwrap();
        let before = c.render();
        c.apply_group(&[stump(&[0., 160.], 1.)]).unwrap();
        assert_eq!(before, c.render());
    }
    let mut c = draw(stripe(1.));
    let before = c.render();
    c.apply_group(&[stump(&[0., 160.], 0.), stump(&[80., 80.], 1.)])
        .unwrap();
    assert_eq!(before, c.render());
}

#[test]
fn stump_group_is_atomic_and_replays_on_opaque_paper() {
    let mut c = Canvas::new(160, 72, 72, Some("#ffffff")).unwrap();
    let before = c.render();
    assert!(c
        .apply_group(&[stripe(1.), stump(&[80., 170.], 1.)])
        .is_err());
    assert_eq!(c.command_count(), 0);
    assert_eq!(c.render(), before);
    c.apply_group(&[stripe(1.), stump(&[0., 160.], 1.)])
        .unwrap();
    let after = c.render();
    let mut plain = Canvas::new(160, 72, 72, Some("#ffffff")).unwrap();
    plain.apply_group(&[stripe(1.)]).unwrap();
    let sum = |p: &[u8]| p.iter().map(|&x| u64::from(x)).sum::<u64>();
    assert_eq!(sum(&after), sum(&plain.render()));
    assert_ne!(after, plain.render());
    c.undo(1).unwrap();
    assert_eq!(c.render(), before);
    c.redo(1).unwrap();
    let mut saved = Canvas::from_project_bytes(&c.to_project_bytes().unwrap()).unwrap();
    assert_eq!(saved.render(), after);
    let rub = stump(&[160., 0.], 0.8);
    for page in [&mut c, &mut saved] {
        page.apply_group(std::slice::from_ref(&rub)).unwrap();
    }
    assert_eq!(saved.render(), c.render());
    assert_ne!(after, c.render());
    let export = |page: &Canvas| {
        page.encode_with_supersampling(ExportFormat::Png, None, Some(2))
            .unwrap()
    };
    assert_eq!(export(&c), export(&saved));
}

#[test]
fn layered_pressure_and_repeated_contacts_fill_gaps_on_the_same_patch() {
    for retrace in [false, true] {
        for softness in [0.65, 0.83, 1.] {
            let mut previous = [0.; 4];
            for pressure in [0.12, 0.36, 0.65, 0.92] {
                let mut last = 0.;
                for (i, passes) in [1, 2, 4, 8].into_iter().enumerate() {
                    let cmd = shade(pressure, softness, 0.62, if retrace { passes } else { 1 });
                    let paint = |stroke: DrawCommand| {
                        let mut c = Canvas::new(160, 72, 72, None).unwrap();
                        c.apply_group(&vec![stroke; if retrace { 1 } else { passes }]).unwrap();
                        interior(&c)
                    };
                    let (mean, spread) = paint(cmd.clone());
                    assert!(mean > last && mean > previous[i]);
                    if pressure >= 0.65 && passes >= 2 {
                        assert!(spread < paint(textured(cmd)).1);
                    }
                    previous[i] = mean;
                    last = mean;
                }
            }
        }
    }
}

#[test]
fn layered_replay_preserves_settling_and_export() {
    let first = shade(0.6, 0.83, 0.6, 1);
    let mut c = draw(first);
    let mut saved = Canvas::from_project_bytes(&c.to_project_bytes().unwrap()).unwrap();
    let mut next = shade(0.85, 0.65, 0.7, 1);
    if let DrawCommand::Graphite { buildup, .. } = &mut next {
        *buildup = false;
    }
    c.apply_group(std::slice::from_ref(&next)).unwrap();
    let page = c.render();
    c.undo(1).unwrap();
    assert_eq!(c.render(), saved.render());
    c.redo(1).unwrap();
    saved.apply_group(&[next]).unwrap();
    assert_eq!(page, saved.render());
    assert_eq!(page, c.render());
    for factor in [2, 4] {
        let export = |c: &Canvas| c.encode_with_supersampling(ExportFormat::Png, None, Some(factor)).unwrap();
        assert_eq!(export(&c), export(&saved));
    }
}

#[test]
fn textured_sheet_respects_depth_and_grain() {
    let mut c = Canvas::new(160, 72, 72, None).unwrap();
    let invalid = textured(broad(&[10., 150.], true, 0.5, 0.25));
    assert!(c.apply_group(&[invalid]).is_err());
    assert_eq!(c.command_count(), 0);
    let plain = broad(&[10., 150.], true, 0., 0.75);
    assert_eq!(draw(plain.clone()).render(), draw(textured(plain)).render());
}

#[test]
fn textured_sheet_keeps_hairlines_and_changes_wide_marks() {
    for (radius, same) in [(0.12, true), (0.28, false), (8., false)] {
        let mut cmd = hairline(true, 0.75);
        if let DrawCommand::Graphite { radius: r, .. } = &mut cmd {
            *r = radius;
        }
        let a = draw(sketch(cmd.clone()));
        let b = draw(textured(cmd));
        for factor in [1, 2, 4] {
            let png = |page: &Canvas| {
                page.encode_with_supersampling(ExportFormat::Png, None, Some(factor)).unwrap()
            };
            assert_eq!(png(&a) == png(&b), same);
        }
    }
}

#[test]
fn textured_paper_replays_with_the_same_deposits() {
    let cmd = textured(broad(&[10., 150., 10.], true, 0.7, 0.75));
    let mut c = draw(cmd.clone());
    let mut saved = Canvas::from_project_bytes(&c.to_project_bytes().unwrap()).unwrap();
    assert_eq!(c.render(), saved.render());
    c.undo(1).unwrap();
    c.redo(1).unwrap();
    for canvas in [&mut saved, &mut c] {
        canvas.apply_group(std::slice::from_ref(&cmd)).unwrap();
    }
    assert_eq!(c.render(), saved.render());
}

#[test]
fn sketch_needs_medium_tooth() {
    let mut c = Canvas::new(160, 72, 72, None).unwrap();
    for cmd in [
        mark(&[12., 144.], 0.6, false, 0.5),
        broad(&[12., 144.], true, 0.5, 0.25),
    ] {
        assert!(c.apply_group(&[sketch(cmd)]).is_err());
        assert_eq!(c.command_count(), 0);
    }
}

fn broad(xs: &[f32], flat_face: bool, grain: f32, depth: f32) -> DrawCommand {
    let mut cmd = rub(mark(xs, 0.28, true, grain));
    if let DrawCommand::Graphite { tooth, flat, .. } = &mut cmd {
        *tooth = Some(depth);
        *flat = flat_face;
    }
    cmd
}

#[test]
fn textured_impression_survives_history_and_only_affects_covered_paper() {
    let mut base = on_paper(-0.33, 0.25, 0.75);
    if let DrawCommand::Graphite {
        points,
        imprint,
        flat,
        ..
    } = &mut base
    {
        points[1].x = 85.;
        *imprint = true;
        *flat = true;
    }
    let soft = on_paper(0.75, 0.25, 0.75);
    let mut sheet = draw(base.clone());
    let first = sheet.render();
    let mut saved = Canvas::from_project_bytes(&sheet.to_project_bytes().unwrap()).unwrap();
    sheet.apply_group(std::slice::from_ref(&soft)).unwrap();
    saved.apply_group(std::slice::from_ref(&soft)).unwrap();
    let painted = sheet.render();
    assert_eq!(painted, saved.render());
    sheet.undo(1).unwrap();
    assert_eq!(first, sheet.render());
    sheet.redo(1).unwrap();
    assert_eq!(painted, sheet.render());
    let alone = alpha(&draw(soft.clone()));
    let a = alpha(&sheet);
    assert_eq!(
        &a[36 * 160 + 100..36 * 160 + 138],
        &alone[36 * 160 + 100..36 * 160 + 138]
    );
    if let DrawCommand::Graphite { imprint, .. } = &mut base {
        *imprint = false;
    }
    let mut plain = draw(base);
    plain.apply_group(&[soft]).unwrap();
    let b = alpha(&plain);
    assert_ne!(
        &a[36 * 160 + 30..36 * 160 + 70],
        &b[36 * 160 + 30..36 * 160 + 70]
    );
    for factor in [2, 4] {
        let render = |page: &Canvas| {
            page.encode_with_supersampling(ExportFormat::Png, None, Some(factor))
                .unwrap()
        };
        assert_eq!(render(&saved), render(&sheet));
        assert_ne!(render(&sheet), render(&plain));
    }
}

#[test]
fn imprint_respects_grain_and_opacity_and_rejects_unusable_settings() {
    let mut hard = on_paper(-0.33, 0.25, 0.);
    if let DrawCommand::Graphite { imprint, .. } = &mut hard {
        *imprint = true;
    }
    let a = alpha(&draw(hard.clone()));
    assert!(a[36 * 160 + 30..36 * 160 + 130]
        .windows(2)
        .all(|v| v[0] == v[1]));
    if let DrawCommand::Graphite { opacity, .. } = &mut hard {
        *opacity = 0.;
    }
    let mut c = draw(hard.clone());
    let soft = on_paper(0.75, 0.25, 0.75);
    c.apply_group(std::slice::from_ref(&soft)).unwrap();
    assert_eq!(c.render(), draw(soft).render());
    for (grade, depth) in [(0., None), (0.35, Some(0.75))] {
        if let DrawCommand::Graphite {
            softness, tooth, ..
        } = &mut hard
        {
            *softness = grade;
            *tooth = depth;
        }
        assert!(c.apply_group(std::slice::from_ref(&hard)).is_err());
    }
}

#[test]
fn flat_returns_clear_the_page_sooner_at_both_ends() {
    let xs = [15., 145., 15.];
    let side = alpha(&draw(broad(&xs, false, 0., 0.75)));
    let flat = alpha(&draw(broad(&xs, true, 0., 0.75)));
    assert_eq!(flat[36 * 160 + 8], 0);
    assert_eq!(flat[36 * 160 + 151], 0);
    for x in [25, 134] {
        let i = 36 * 160 + x;
        assert!(flat[i] > side[i]);
        assert_eq!(flat[i], flat[36 * 160 + 80]);
    }
    for x in [15, 80, 144] {
        let i = 36 * 160 + x;
        assert_eq!(flat[i], side[i]);
    }
    let dense = draw(broad(
        &[15., 20., 110., 145., 139., 70., 15.],
        true,
        0.,
        0.75,
    ));
    assert_eq!(flat, alpha(&dense));
}

#[test]
fn flat_lateral_move_does_not_depend_on_subdivision() {
    let paint = |n: usize| {
        let mut cmd = broad(&[15., 145.], true, 0., 0.75);
        if let DrawCommand::Graphite { points, .. } = &mut cmd {
            for i in 1..=n {
                points.push(Point::new(145., 36. + 8. * i as f32 / n as f32, 0.28));
            }
            points.push(Point::new(15., 44., 0.28));
        }
        alpha(&draw(cmd))
    };
    let a = paint(1);
    let b = paint(16);
    assert!(a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 1));
    // The return should not leave a circular cap a full radius beyond the turn.
    assert_eq!(a[40 * 160 + 152], 0);
}

#[test]
fn flat_keeps_right_angles_single_and_rejects_missing_paper() {
    let mut cmd = broad(&[10., 80., 80.], true, 0.7, 0.75);
    if let DrawCommand::Graphite { points, .. } = &mut cmd {
        points[2].y = 70.;
    }
    let painted = draw(cmd.clone());
    if let DrawCommand::Graphite { buildup, .. } = &mut cmd {
        *buildup = false;
    }
    assert_eq!(painted.render(), draw(cmd.clone()).render());
    if let DrawCommand::Graphite { tooth, .. } = &mut cmd {
        *tooth = None;
    }
    let mut page = draw(on_paper(0.83, 0.75, 0.));
    let original = page.render();
    assert!(page.apply_group(&[cmd]).is_err());
    assert_eq!(page.render(), original);
}

#[test]
fn flat_smooth_paper_reduces_local_contrast_without_losing_texture() {
    let contrast = |flat| {
        let a = alpha(&draw(broad(&[5., 155., 5.], flat, 0.75, 0.25)));
        a[36 * 160 + 30..36 * 160 + 130]
            .windows(2)
            .map(|p| p[0].abs_diff(p[1]) as usize)
            .sum::<usize>()
    };
    assert!(contrast(true) > 0);
    assert!(contrast(true) < contrast(false));
}

#[test]
fn flat_project_replay_and_supersampling_keep_the_contact_model() {
    let mut page = draw(broad(&[15., 145., 15.], true, 0., 0.75));
    let restored = Canvas::from_project_bytes(&page.to_project_bytes().unwrap()).unwrap();
    page.undo(1).unwrap();
    page.redo(1).unwrap();
    assert_eq!(page.render(), restored.render());
    for factor in [2, 4] {
        let bytes = restored
            .encode_with_supersampling(ExportFormat::Png, None, Some(factor))
            .unwrap();
        let pixels = image::load_from_memory(&bytes).unwrap().to_rgba8();
        assert!(pixels.get_pixel(25, 36)[3].abs_diff(pixels.get_pixel(80, 36)[3]) <= 2);
    }
}

#[test]
fn separated_passes_build_up_without_counting_samples() {
    let center = |c: &Canvas| alpha(c)[36 * 160 + 80];
    let mut previous = 0;
    for n in [1, 2, 4, 8] {
        let xs: Vec<_> = (0..=n)
            .map(|i| if i % 2 == 0 { 15. } else { 145. })
            .collect();
        let cmd = mark(&xs, 0.15, false, 0.);
        let c = draw(rub(cmd.clone()));
        assert!(center(&c) > previous);
        previous = center(&c);
        let single = center(&draw(cmd));
        let expected = 255. * (1. - (1. - single as f32 / 255.).powi(n));
        assert!((center(&c) as f32 - expected).abs() < 1.5);
    }
    let sparse = draw(rub(mark(&[15., 145., 15.], 0.4, true, 0.75)));
    let dense = draw(rub(mark(
        &[15., 60., 112., 145., 122., 70., 15.],
        0.4,
        true,
        0.75,
    )));
    assert_eq!(sparse.render(), dense.render());
}

#[test]
fn buildup_leaves_turns_and_loop_seams_alone() {
    let mut cmd = mark(&[40., 120., 120., 40., 40.], 0.7, true, 0.75);
    if let DrawCommand::Graphite { points, .. } = &mut cmd {
        points[0].y = 10.;
        points[1].y = 10.;
        points[2].y = 62.;
        points[3].y = 62.;
        points[4].y = 10.;
    }
    assert_eq!(draw(cmd.clone()).render(), draw(rub(cmd)).render());
}

#[test]
fn partial_returns_do_not_make_a_hard_band() {
    let c = draw(rub(mark(&[15., 145., 15.], 0.35, true, 0.)));
    let mask = alpha(&c);
    let row = &mask[36 * 160 + 90..36 * 160 + 144];
    assert!(row[0] > row[row.len() - 1]);
    assert!(row.windows(2).all(|p| p[0].abs_diff(p[1]) < 20));
}

#[test]
fn crossing_paints_twice_and_survives_project_replay() {
    let mut cmd = mark(&[5., 155., 5., 155.], 0.45, false, 0.);
    if let DrawCommand::Graphite { points, radius, .. } = &mut cmd {
        *radius = 5.;
        for (p, y) in points.iter_mut().zip([5., 67., 67., 5.]) {
            p.y = y;
        }
    }
    let old = draw(cmd.clone());
    let c = draw(rub(cmd));
    let center = 36 * 160 + 80;
    assert!(alpha(&c)[center] > alpha(&old)[center]);
    let saved = Canvas::from_project_bytes(&c.to_project_bytes().unwrap()).unwrap();
    assert_eq!(
        draw(saved.command_history()[0].clone()).render(),
        c.render()
    );
    for factor in [2, 4] {
        let pixel = |canvas: &Canvas| {
            let png = canvas
                .encode_with_supersampling(ExportFormat::Png, None, Some(factor))
                .unwrap();
            image::load_from_memory(&png)
                .unwrap()
                .to_rgba8()
                .get_pixel(80, 36)[3]
        };
        assert!(pixel(&saved) > pixel(&old));
    }
}

fn alpha(c: &Canvas) -> Vec<u8> {
    c.render().chunks_exact(4).map(|p| p[3]).collect()
}

fn on_paper(grade: f32, depth: f32, grain: f32) -> DrawCommand {
    let mut cmd = rub(mark(&[20., 140.], 0.35, true, grain));
    if let DrawCommand::Graphite {
        softness, tooth, ..
    } = &mut cmd
    {
        *softness = grade;
        *tooth = Some(depth);
    }
    cmd
}

#[test]
fn layering_follows_grade_order_across_groups_and_after_reload() {
    for depth in [0.25, 0.75] {
        let soft = on_paper(0.83, depth, 0.);
        let hard = on_paper(-0.15, depth, 0.);
        let mut first = draw(soft.clone());
        let mut reloaded = Canvas::from_project_bytes(&first.to_project_bytes().unwrap()).unwrap();
        reloaded.apply_group(std::slice::from_ref(&hard)).unwrap();
        let mut reverse = draw(hard.clone());
        reverse.apply_group(&[soft]).unwrap();
        first.apply_group(&[hard]).unwrap();
        let center = 36 * 160 + 80;
        assert!(alpha(&first)[center] > alpha(&reverse)[center]);
        assert_eq!(first.render(), reloaded.render());
        let before = first.render();
        let edit = || Correction {
            front: true,
            ..Default::default()
        };
        let preview = first.review_paint(0..1, edit(), false).unwrap();
        assert!(preview.before.covered_percent > 20.);
        assert_eq!(first.render(), before);
        first.review_paint(0..1, edit(), true).unwrap();
        assert_eq!(first.render(), reverse.render());
        first.undo(1).unwrap();
        assert_eq!(first.render(), before);
        first.redo(1).unwrap();
        assert_eq!(first.render(), reverse.render());
        for factor in [2, 4] {
            let export = |c: &Canvas| {
                let png = c
                    .encode_with_supersampling(ExportFormat::Png, None, Some(factor))
                    .unwrap();
                image::load_from_memory(&png)
                    .unwrap()
                    .to_rgba8()
                    .get_pixel(80, 36)[3]
            };
            assert!(export(&reloaded) > export(&reverse));
        }
    }
}

#[test]
fn deposits_are_local_to_the_mark_and_layer_and_clear_with_it() {
    let mut soft = on_paper(1., 0.75, 0.7);
    if let DrawCommand::Graphite { points, .. } = &mut soft {
        points[1].x = 65.;
    }
    let hard = on_paper(0., 0.75, 0.7);
    let clean = draw(hard.clone());
    let mut c = draw(soft.clone());
    c.apply_group(&[
        DrawCommand::LayerCreate {
            name: "fresh".into(),
            opacity: 1.,
        },
        hard.clone(),
        DrawCommand::LayerSelect {
            layer: "base".into(),
        },
        hard.clone(),
    ])
    .unwrap();
    assert_eq!(c.layers[1].pixels, clean.render());
    let mut same = draw(soft);
    same.apply_group(std::slice::from_ref(&hard)).unwrap();
    assert_eq!(c.layers[0].pixels, same.render());
    assert_eq!(alpha(&same)[36 * 160 + 110], alpha(&clean)[36 * 160 + 110]);
    c.apply_group(&[DrawCommand::ClearLayer, hard]).unwrap();
    assert_eq!(c.layers[0].pixels, clean.render());
}

#[test]
fn no_ghost_deposits_after_invalid_or_invisible_marks() {
    let mut c = Canvas::new(160, 72, 72, None).unwrap();
    let soft = on_paper(1., 0.75, 0.7);
    let hard = on_paper(-0.15, 0.75, 0.7);
    for bad in [-0.1, 1.01, f32::NAN] {
        assert!(c
            .apply_group(&[soft.clone(), on_paper(0., bad, 0.)])
            .is_err());
    }
    let mut faint = soft.clone();
    let mut lift = soft;
    if let DrawCommand::Graphite { opacity, .. } = &mut faint {
        *opacity = 0.;
    }
    if let DrawCommand::Graphite { points, .. } = &mut lift {
        for p in points {
            p.pressure = 0.;
        }
    }
    c.apply_group(&[faint, lift, hard.clone()]).unwrap();
    assert_eq!(c.render(), draw(hard).render());
}

#[test]
fn changing_media_ends_the_run_and_undo_restores_the_bed() {
    let soft = on_paper(0.83, 0.75, 0.);
    let hard = on_paper(-0.15, 0.75, 0.);
    let mut c = draw(soft.clone());
    let other = mark(&[1., 4.], 0.6, false, 0.);
    c.apply_group(&[other, hard.clone()]).unwrap();
    let isolated = alpha(&c)[36 * 160 + 80];
    c.undo(1).unwrap();
    c.apply_group(std::slice::from_ref(&hard)).unwrap();
    let mut pair = Canvas::new(160, 72, 72, None).unwrap();
    pair.apply_group(&[soft, hard]).unwrap();
    assert_eq!(pair.render(), c.render());
    assert!(alpha(&c)[36 * 160 + 80] > isolated);
}

#[test]
fn medium_paper_has_more_relief_and_grainless_marks_stay_even() {
    let variation = |depth, grain| {
        let a = alpha(&draw(on_paper(0.65, depth, grain)));
        let row = &a[36 * 160 + 30..36 * 160 + 130];
        row.windows(2)
            .map(|p| p[0].abs_diff(p[1]) as usize)
            .sum::<usize>()
    };
    assert_eq!(variation(0.75, 0.), 0);
    assert!(variation(0.75, 0.7) > variation(0.25, 0.7));
}

#[test]
fn extra_samples_do_not_leave_dark_knots() {
    for side in [true, false] {
        let sparse = draw(mark(&[15., 145.], 0.65, side, 0.75));
        let dense = draw(mark(&[15., 35., 36., 80., 145.], 0.65, side, 0.75));
        assert_eq!(sparse.render(), dense.render());
    }
}

#[test]
fn pressure_changes_value_and_width_and_can_lift() {
    let sample = |p| alpha(&draw(mark(&[20., 140.], p, false, 0.)));
    assert!(sample(0.).iter().all(|&a| a == 0));
    let light = sample(0.15);
    let heavy = sample(0.95);
    assert!(light[36 * 160 + 80] < heavy[36 * 160 + 80]);
    assert!(light.iter().filter(|&&a| a > 0).count() < heavy.iter().filter(|&&a| a > 0).count());
    assert_ne!(heavy, alpha(&draw(mark(&[20., 140.], 0.95, true, 0.))));
}

#[test]
fn paper_stays_put_and_retracing_darkens_without_erasing_texture() {
    let cmd = mark(&[0., 160.], 0.4, true, 0.8);
    let mut c = draw(cmd.clone());
    let center = |c: &Canvas| alpha(c)[36 * 160 + 40..36 * 160 + 120].to_vec();
    let once = center(&c);
    assert_eq!(once, center(&draw(mark(&[20., 140.], 0.4, true, 0.8))));
    assert!(once.windows(2).any(|v| v[0] != v[1]));
    let smooth = center(&draw(mark(&[0., 160.], 0.4, true, 0.)));
    assert!(smooth.windows(2).all(|v| v[0] == v[1]));
    c.apply_group(&[cmd]).unwrap();
    let twice = center(&c);
    assert!(once.iter().zip(&twice).all(|(a, b)| a <= b));
    assert_ne!(twice, once);
    assert!(twice.windows(2).any(|v| v[0] != v[1]));
}

#[test]
fn history_review_and_export_preserve_graphite() {
    let mut c = draw(mark(&[20., 140.], 0.6, true, 0.7));
    let original = c.render();
    let edit = || Correction {
        target: Some([40., 6., 120., 26.]),
        ..Default::default()
    };
    let preview = c.review_paint(0..1, edit(), false).unwrap().after.unwrap();
    assert_eq!(original, c.render());
    let after = c.review_paint(0..1, edit(), true).unwrap().after.unwrap();
    assert_eq!(preview.bounds_px, after.bounds_px);
    let moved = c.render();
    assert_ne!(original, moved);
    c.undo(1).unwrap();
    assert_eq!(original, c.render());
    c.redo(1).unwrap();
    let saved = Canvas::from_project_bytes(&c.to_project_bytes().unwrap()).unwrap();
    assert_eq!(saved.render(), moved);
    for factor in [2, 4] {
        let png = saved
            .encode_with_supersampling(ExportFormat::Png, None, Some(factor))
            .unwrap();
        let im = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(im.dimensions(), (160, 72));
        assert!(im.get_pixel(80, 16)[3] > 0);
        assert_eq!(im.get_pixel(80, 36)[3], 0);
    }
}

#[test]
fn tiny_side_strokes_and_bad_commands() {
    let mut cmd = mark(&[0., 160.], 0.5, true, 0.);
    if let DrawCommand::Graphite { radius, .. } = &mut cmd {
        *radius = 0.2;
    }
    let mut c = draw(cmd.clone());
    assert!(alpha(&c)[35 * 160 + 80] > 0);
    let before = c.render();
    if let DrawCommand::Graphite { grain, .. } = &mut cmd {
        *grain = f32::NAN;
    }
    assert!(c
        .apply_group(&[mark(&[1., 40.], 1., false, 0.), cmd])
        .is_err());
    assert_eq!(before, c.render());
}

#[test]
fn old_project_commands_keep_flat_caps_but_new_joins_sweep_the_corner() {
    let mut cmd = mark(&[16., 80., 80.], 1., true, 0.);
    if let DrawCommand::Graphite { points, .. } = &mut cmd {
        points[2].y = 70.;
    }
    let mut old = serde_json::to_value(&cmd).unwrap();
    old.as_object_mut().unwrap().remove("refined");
    old.as_object_mut().unwrap().remove("buildup");
    let original = draw(serde_json::from_value(old).unwrap());
    let revised = draw(cmd);
    // Outside the bend, between the two old flattened caps.
    let i = 30 * 160 + 85;
    assert_eq!(alpha(&original)[i], 0);
    assert!(alpha(&revised)[i] > 0);
    // The two free ends should still be short.
    assert_eq!(alpha(&revised)[36 * 160 + 10], 0);
    for c in [original, revised] {
        let restored = Canvas::from_project_bytes(&c.to_project_bytes().unwrap()).unwrap();
        let replay = draw(restored.command_history()[0].clone());
        assert_eq!(c.render(), replay.render());
        let png = replay
            .encode_with_supersampling(ExportFormat::Png, None, Some(2))
            .unwrap();
        let corner = image::load_from_memory(&png)
            .unwrap()
            .to_rgba8()
            .get_pixel(85, 30)[3];
        assert_eq!(corner > 0, alpha(&c)[i] > 0);
    }
}

#[test]
fn closing_corner_has_no_end_cap_seam() {
    let mut cmd = mark(&[40., 120., 120., 40., 40.], 1., true, 0.);
    if let DrawCommand::Graphite { points, .. } = &mut cmd {
        points[2].y = 66.;
        points[3].y = 66.;
    }
    let mask = alpha(&draw(cmd));
    assert!(mask[30 * 160 + 34] > 0);
    assert_eq!(mask[30 * 160 + 34], mask[30 * 160 + 125]);
}

#[test]
fn light_shading_stays_wide_and_lift_releases_cleanly() {
    let mut cmd = mark(&[20., 140.], 0.07, true, 0.);
    let width = |a: &[u8], x: usize| a.chunks_exact(160).filter(|row| row[x] > 0).count();
    assert!(width(&alpha(&draw(cmd.clone())), 80) >= 16);
    if let DrawCommand::Graphite { points, .. } = &mut cmd {
        points[0].pressure = 1.;
        points[1].pressure = 0.;
    }
    let sparse = alpha(&draw(cmd.clone()));
    if let DrawCommand::Graphite { points, .. } = &mut cmd {
        points.insert(1, Point::new(134., 36., 0.05));
    }
    let dense = alpha(&draw(cmd));
    assert!(width(&dense, 138) < width(&dense, 118) / 2);
    assert_eq!(width(&dense, 140), 0);
    assert!(dense.iter().zip(&sparse).all(|(a, b)| a.abs_diff(*b) <= 1));
}
