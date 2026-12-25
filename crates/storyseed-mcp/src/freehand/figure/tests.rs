use super::*;

#[test]
fn content_fit_reframes_a_tall_prop_and_keeps_hand_attachment() {
    for mirror in [true, false] {
        let mut c = Canvas::new(300, 400, 72, None).unwrap();
        let mut args = json!({"pose":"wave","mirror":mirror,"bounds":[20,10,80,90],
            "parts":[{"at":"right_hand","strokes":[{"points":[[0,0],[8,-52]],"width":3,"brush":"pen"}]}],
            "return_strokes":true});
        assert!(run(&mut c, args.clone()).is_err());
        args["fit"] = json!("content");
        let report = run(&mut c, args).unwrap();
        let hand = pt(&report["anchors"]["right_hand"]);
        let rod = report["draw_curves"]["strokes"]
            .as_array()
            .unwrap()
            .last()
            .unwrap();
        assert!(distance(hand, pt(&rod["points"][0])) < 0.001);
        let tip = pt(&rod["points"][1]);
        assert!((tip[0] > hand[0]) != mirror && tip[1] < hand[1]);
        let painted = c.render();
        assert!(painted.iter().any(|&n| n > 0));
        for (i, p) in painted.chunks_exact(4).enumerate() {
            if p[3] != 0 {
                assert!((60..240).contains(&(i % 300)) && (40..360).contains(&(i / 300)));
            }
        }
    }
}

#[test]
fn narrow_bounds_fit_character_without_widening_it() {
    let mut c = Canvas::new(400, 400, 72, None).unwrap();
    let mut args = json!({"bounds":[40,0,60,100],"preview_only":true});
    let a = run(&mut c, args.clone()).unwrap();
    args["fit"] = json!("content");
    let b = run(&mut c, args).unwrap();
    assert_eq!(a["local_anchors"], b["local_anchors"]);
    assert!(b["frame"][2].as_f64().unwrap() > a["frame"][2].as_f64().unwrap() * 1.4);
    assert_eq!(b["frame"][2], b["frame"][3]);
}

#[test]
fn preview_exports_editable_strokes_in_paint_order() {
    let mut c = Canvas::new(190, 210, 72, None).unwrap();
    let blank = c.render();
    let mut args = json!({"pose":"wave","mirror":true,"preview_only":true,"return_strokes":true,
    "parts":[{"at":"right_hand","strokes":[
        {"brush":"fur","points":[[0,0],[8,-2]],"width":3,"seed":98},
        {"brush":"fill","light":"top_right","shadow":false,"points":[[0,0],[6,-2],[10,7]]}
    ]}]});
    let report = run(&mut c, args.clone()).unwrap();
    assert_eq!(c.render(), blank);
    let mut curves = report["draw_curves"].clone();
    assert_eq!(
        curves["strokes"].as_array().unwrap().len() as u64,
        report["stroke_count"].as_u64().unwrap()
    );
    assert_eq!(
        curves["strokes"].as_array().unwrap().last().unwrap()["shadow"],
        false
    );
    serde_json::from_value::<CurvesArgs>(curves.clone())
        .unwrap()
        .run(&mut c)
        .unwrap();
    let original = c.render();
    c.undo(1).unwrap();
    args["preview_only"] = json!(false);
    args["return_strokes"] = json!(false);
    let result = run(&mut c, args).unwrap();
    assert!(result.get("draw_curves").is_none());
    assert_eq!(original, c.render());
    c.undo(1).unwrap();
    curves["strokes"].as_array_mut().unwrap().pop();
    serde_json::from_value::<CurvesArgs>(curves)
        .unwrap()
        .run(&mut c)
        .unwrap();
    assert_ne!(original, c.render());
}

#[test]
fn documented_examples_render_as_shown() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/examples");
    for name in ["figure-lineup", "figure-poses", "dragonfly", "koi"] {
        let input = std::fs::read(dir.join(format!("{name}.json"))).unwrap();
        let examples: Vec<FigureArgs> = serde_json::from_slice(&input).unwrap();
        let expected = image::open(dir.join(format!("{name}.png")))
            .unwrap()
            .to_rgba8();
        let (w, h) = expected.dimensions();
        let bg = if name == "koi" { "#0D4453" } else { "#FFF1DA" };
        let mut c = Canvas::new(w, h, 72, Some(bg)).unwrap();
        for example in examples {
            example.run(&mut c).unwrap();
        }
        let actual = c.render();
        // Allow tiny platform differences in curve rasterization.
        let error: u64 = actual
            .iter()
            .zip(expected.as_raw())
            .map(|(a, b)| a.abs_diff(*b) as u64)
            .sum();
        assert!(
            error < actual.len() as u64 / 100,
            "{name} differs by {error}"
        );
    }
}

#[test]
fn tapered_bones_export_one_pressure_per_joint() {
    let mut c = Canvas::new(200, 100, 72, None).unwrap();
    let mut args = json!({"subject":"custom","joints":{"a":[15,50],"b":[45,32],"c":[85,60]},
        "bones":[{"path":["a","b","c"],"widths":[10,20,5]}],
        "return_strokes":true,"preview_only":true});
    let report = run(&mut c, args.clone()).unwrap();
    let s = &report["draw_curves"]["strokes"][0];
    assert_eq!(s["pressure"], json!([0.5, 1.0, 0.25]));
    assert_eq!(s["width"], 20.);
    assert_eq!(s["curve"], "natural");
    for widths in [json!([1, 2]), json!([0, 2, 3]), json!([3, 101, 5])] {
        args["bones"][0]["widths"] = widths;
        assert!(run(&mut c, args.clone()).is_err());
    }
}

#[test]
fn reflected_copies_match_two_explicit_parts() {
    let mut args = json!({"subject":"custom","joints":{"a":[50,50],"b":[90,50],"c":[10,50]},
        "parts":[{"at":"a","to":"b","copies":[{"at":"a","to":"c","flip":true}],
        "strokes":[{"points":[[10,20],[90,20]],"brush":"pen","width":6}]}]});
    let mut c = Canvas::new(100, 100, 72, None).unwrap();
    assert_eq!(run(&mut c, args.clone()).unwrap()["stroke_count"], 2);
    let expected = c.render();
    c.undo(1).unwrap();
    args["parts"][0]["copies"] = json!([]);
    let mut other = args["parts"][0].clone();
    other["to"] = json!("c");
    other["strokes"][0]["points"] = json!([[10, -20], [90, -20]]);
    args["parts"].as_array_mut().unwrap().push(other);
    run(&mut c, args).unwrap();
    assert_eq!(expected, c.render());
}

fn run(c: &mut Canvas, mut args: Value) -> Result<Value> {
    args["composition_id"] = json!("test");
    serde_json::from_value::<FigureArgs>(args)?.run(c)
}
fn pt(v: &Value) -> Pt {
    serde_json::from_value(v.clone()).unwrap()
}
fn distance(a: Pt, b: Pt) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

#[test]
fn every_preset_previews_replays_and_restores() {
    for args in [
        json!({}),
        json!({"pose":"挥手"}),
        json!({"pose":"stride","mirror":true}),
        json!({"pose":"jump","expression":"closed"}),
        json!({"subject":"猫"}),
        json!({"subject":"狐狸","expression":"surprised"}),
        json!({"subject":"cat","style":"skeleton"}),
    ] {
        let mut c = Canvas::new(140, 108, 72, None).unwrap();
        let blank = c.render();
        let mut preview = args.clone();
        preview["preview_only"] = json!(true);
        let report = run(&mut c, preview).unwrap();
        assert_eq!(c.render(), blank);
        assert_eq!(report["adjusted_targets"], json!([]));
        assert_eq!(report["anchors"], run(&mut c, args).unwrap()["anchors"]);
        let pixels = c.render();
        assert_ne!(pixels, blank);
        c.undo(1).unwrap();
        assert_eq!(blank, c.render());
        c.redo(1).unwrap();
        assert_eq!(pixels, c.render());
        assert_eq!(
            pixels,
            Canvas::from_project_bytes(&c.to_project_bytes().unwrap())
                .unwrap()
                .render()
        );
        let data = c
            .encode_with_supersampling(storyseed_core::ExportFormat::Png, None, Some(2))
            .unwrap();
        assert!(image::load_from_memory(&data)
            .unwrap()
            .to_rgba8()
            .pixels()
            .any(|p| p[3] > 0));
    }
}

#[test]
fn skeleton_matches_render_in_non_square_frame() {
    let mut c = Canvas::new(360, 180, 72, None).unwrap();
    let mut args =
        json!({"bounds":[20,10,90,90],"pose":"wave","head_scale":1.25,"preview_only":true});
    let a = run(&mut c, args.clone()).unwrap();
    args["style"] = json!("skeleton");
    let b = run(&mut c, args.clone()).unwrap();
    assert_eq!(a["anchors"], b["anchors"]);
    args["mirror"] = json!(true);
    let mirror = run(&mut c, args).unwrap();
    for (name, p) in a["anchors"].as_object().unwrap() {
        let [x, y] = pt(p);
        let q = pt(&mirror["anchors"][name]);
        assert!((x + q[0] - 396.).abs() < 0.001);
        assert_eq!(y, q[1]);
    }
}

#[test]
fn custom_targets_do_not_stretch_bones_or_move_the_torso() {
    let mut c = Canvas::new(160, 120, 72, None).unwrap();
    let initial = run(&mut c, json!({"preview_only":true})).unwrap();
    for target in [[58., 33.], [61., 20.], [100., 100.], [0., 0.]] {
        let q = run(&mut c, json!({"right_hand":target,"preview_only":true})).unwrap();
        let joints = &q["local_anchors"];
        assert_eq!(joints["neck"], initial["local_anchors"]["neck"]);
        let [a, b, z] = ["right_shoulder", "right_elbow", "right_hand"].map(|k| pt(&joints[k]));
        assert!((distance(a, b) - 14.23).abs() < 0.001);
        assert!((distance(b, z) - 14.23).abs() < 0.001);
        if target == [61., 20.] {
            assert!(distance(z, target) < 0.001);
            assert_eq!(q["adjusted_targets"], json!([]));
        } else {
            assert_eq!(q["adjusted_targets"], json!(["right_hand"]));
        }
    }
}

#[test]
fn parts_follow_bones_and_mirror() {
    let mut c = Canvas::new(100, 100, 72, None).unwrap();
    let mut args = json!({"subject":"custom","joints":{"a":[50,20],"b":[50,70]},
        "bones":[{"path":["a","b"],"width":6,"color":"#00CC00"}],
        "parts":[{"at":"a","to":"b","strokes":[{"points":[[0,20],[100,20]],"brush":"pen","width":6,"color":"#CC0033"}]}]});
    for (mirror, x) in [(false, 40), (true, 60)] {
        args["mirror"] = json!(mirror);
        let r = run(&mut c, args.clone()).unwrap();
        assert_eq!(r["stroke_count"], 2);
        let p = c.render();
        let pixel = |x: usize| &p[(4500 + x) * 4..(4500 + x) * 4 + 4];
        assert_eq!(pixel(50), [0, 204, 0, 255]);
        assert_eq!(pixel(x), [204, 0, 51, 255]);
        assert_eq!(pixel(100 - x)[3], 0);
        c.undo(1).unwrap();
    }
}

#[test]
fn bad_inputs_leave_canvas_and_history_alone() {
    let mut c = Canvas::new(160, 160, 72, None).unwrap();
    let before = c.to_project_bytes().unwrap();
    for args in [
        json!({"subject":"fox","pose":"jump"}),
        json!({"subject":"cat","skin":"#aabbcc"}),
        json!({"bounds":[0,1,0,1]}),
        json!({"head_scale":1.5}),
        json!({"right_hand":[101,70]}),
        json!({"color":"xyz"}),
        json!({"pose":"unknown"}),
        json!({"joints":{"p":[0,0]}}),
        json!({"subject":"custom","joints":{"a":[20,30]},"bones":[{"path":["a","missing"]}]}),
        json!({"parts":[{"at":"right_hand","strokes":[{"points":[[0,0],[0,200]],"width":2}]}]}),
    ] {
        assert!(run(&mut c, args.clone()).is_err(), "{args}");
        assert_eq!(before, c.to_project_bytes().unwrap());
    }
}

#[test]
fn smooth_fill_keeps_fractional_edges_and_repeats() {
    let mut c = Canvas::new(100, 100, 72, None).unwrap();
    let args: CurvesArgs = serde_json::from_value(json!({"composition_id":"test","antialias":true,
        "strokes":[{"brush":"fill","points":[[4.5,5],[20,5],[20,25],[4.5,25]],
            "corners":[1,2,3,4],"repeat":{"step":[40,0],"count":2}}]}))
    .unwrap();
    args.run(&mut c).unwrap();
    let pixels = c.render();
    for x in [4, 44] {
        assert_eq!(pixels[(1500 + x) * 4 + 3], 128);
        assert_eq!(pixels[(1500 + x + 1) * 4 + 3], 255);
        assert_eq!(pixels[(1500 + x - 1) * 4 + 3], 0);
    }
}
