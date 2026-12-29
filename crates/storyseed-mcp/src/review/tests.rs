use super::*;

#[test]
fn clipped_pen_uses_room_for_its_full_tip() {
    let mut c = Canvas::new(100, 100, 72, None).unwrap();
    paint(
        &mut c,
        json!([{"brush":"pen","points":[[0,20],[0,70]],"width":16}]),
    );
    let r = review(&mut c, json!({"auto_place":true,"apply":true})).unwrap();
    assert_eq!(r["before"]["touches_edge"], true);
    assert_eq!(r["after"]["touches_edge"], false);
    assert!(r["after"]["painted_pixels"].as_u64() > r["before"]["painted_pixels"].as_u64());
}

#[test]
fn layer_opacity_is_separate_from_upper_layer_coverage() {
    let mut c = Canvas::new(100, 100, 72, None).unwrap();
    c.apply_commands(&[DrawCommand::LayerCreate {
        name: "top".into(),
        opacity: 0.5,
    }])
    .unwrap();
    paint(&mut c, json!([rect(10, 10, 20, 20)]));
    let upper = review(&mut c, json!({})).unwrap();
    assert_eq!(upper["before"]["layer_opacity"], 0.5);
    assert_eq!(upper["before"]["covered_percent"], 0.);
    c.apply_commands(&[DrawCommand::LayerSelect {
        layer: "base".into(),
    }])
    .unwrap();
    paint(&mut c, json!([rect(10, 10, 20, 20)]));
    let r = review(&mut c, json!({"auto_place":true})).unwrap();
    assert_eq!(r["before"]["covered_percent"], 50.);
    assert_eq!(r["after"]["covered_percent"], 0.);
}
use crate::freehand::{figure::FigureArgs, CurvesArgs};
use storyseed_core::DrawCommand;

fn review(c: &mut Canvas, mut args: Value) -> Result<Value> {
    args["composition_id"] = json!("test");
    serde_json::from_value::<ReviewArgs>(args)?.run(c)
}

fn rect(x: u32, y: u32, w: u32, h: u32) -> Value {
    json!({"brush":"fill","points":[[x,y],[x+w,y],[x+w,y+h],[x,y+h]],"corners":[1,2,3,4]})
}

fn paint(c: &mut Canvas, strokes: Value) -> Value {
    serde_json::from_value::<CurvesArgs>(
        json!({"composition_id":"test","antialias":true,"units":"px","strokes":strokes}),
    )
    .unwrap()
    .run(c)
    .unwrap()
}

#[test]
fn same_color_is_still_coverage_and_opaque_background_is_ignored() {
    let mut c = Canvas::new(200, 100, 72, Some("#FFFFFF")).unwrap();
    let mut front = rect(30, 10, 20, 20);
    front["opacity"] = json!(0.5);
    paint(&mut c, json!([rect(10, 10, 40, 20), front]));
    let r = review(&mut c, json!({"stroke":1})).unwrap();
    let m = &r["before"];
    assert_eq!(m["bounds_px"], json!([10, 10, 50, 30]));
    assert_eq!(m["visible_pixels"], 800);
    assert_eq!(m["perimeter_px"], 120);
    assert_eq!(m["aspect_ratio"], 2.0);
    assert_eq!(m["covered_percent"], 25.1);
    assert_eq!(m["findings"], json!(["partly_covered"]));
    assert_eq!(m["center"], json!([15.0, 20.0]));
    assert_eq!(r["applied"], false);
}

#[test]
fn edge_and_repeated_strokes_are_addressable_as_one_group() {
    let mut c = Canvas::new(200, 100, 72, None).unwrap();
    paint(&mut c, json!([rect(180, 80, 20, 20)]));
    let mut shape = rect(0, 0, 20, 20);
    shape["repeat"] = json!({"count":2,"step":[40,0]});
    let a = paint(&mut c, json!([shape, rect(90, 40, 10, 10)]));
    assert_eq!(a["command_range"], json!([2, 4]));
    assert_eq!(a["strokes"][0]["command_range"], json!([2, 3]));
    assert_eq!(a["strokes"][1]["command_range"], json!([4, 4]));
    let id = c.id.clone();
    let r = review(
        &mut c,
        json!({"command_range":[2,3],"target":[20,20,80,80],"apply":true}),
    )
    .unwrap();
    assert_eq!(r["before"]["touches_edge"], true);
    assert_eq!(r["after"]["bounds_px"], json!([40, 30, 160, 70]));
    assert_eq!(r["after"]["aspect_ratio"], 3.);
    assert_eq!(c.id, id);
    assert_eq!(c.command_count(), 4);
    assert_eq!(
        review(&mut c, json!({"command_range":[2,3]})).unwrap()["before"],
        r["after"]
    );
}

#[test]
fn hidden_marks_move_to_front_and_undo_is_atomic() {
    let mut c = Canvas::new(100, 100, 72, None).unwrap();
    let mut mark = rect(20, 20, 20, 20);
    mark["color"] = json!("#FF0000");
    paint(&mut c, json!([mark, rect(0, 0, 100, 100)]));
    let before = c.render();
    let rev = c.revision;
    assert!(review(&mut c, json!({"stroke":1,"auto_place":true,"apply":true})).is_err());
    let mut args = json!({"stroke":1,"front":true,"revision":rev});
    let p = review(&mut c, args.clone()).unwrap();
    assert_eq!(p["before"]["findings"], json!(["hidden"]));
    assert_eq!(p["before"]["visible_bounds_px"], Value::Null);
    assert_eq!(p["after_range"], json!([2, 2]));
    assert_eq!(c.render(), before);
    args["apply"] = json!(true);
    let r = review(&mut c, args.clone()).unwrap();
    assert_eq!(r["command_range"], json!([2, 2]));
    assert_eq!(r["after"], p["after"]);
    assert_eq!(c.revision, rev + 1);
    let after = c.render();
    assert_ne!(after, before);
    assert!(review(&mut c, args).is_err());
    assert_eq!(
        Canvas::from_project_bytes(&c.to_project_bytes().unwrap())
            .unwrap()
            .render(),
        after
    );
    c.undo(1).unwrap();
    assert_eq!(c.render(), before);
    c.redo(1).unwrap();
    assert_eq!(c.render(), after);
}

#[test]
fn figure_range_preserves_relative_locations() {
    let mut c = Canvas::new(280, 140, 72, None).unwrap();
    let report = serde_json::from_value::<FigureArgs>(
        json!({"composition_id":"test","bounds":[0,0,50,100],"pose":"wave"}),
    )
    .unwrap()
    .run(&mut c)
    .unwrap();
    let range = report["command_range"].clone();
    assert_eq!(range[1], report["stroke_count"]);
    let r = review(
        &mut c,
        json!({"command_range":range,"center":[75,50],"apply":true}),
    )
    .unwrap();
    let p = &r["after"]["center"];
    assert!((p[0].as_f64().unwrap() - 75.).abs() < 0.5);
    assert!((p[1].as_f64().unwrap() - 50.).abs() < 0.5);
    assert_eq!(c.command_count(), range[1].as_u64().unwrap() as usize);
}

#[test]
fn invalid_and_unsupported_reviews_leave_history_intact() {
    let mut c = Canvas::new(100, 100, 72, None).unwrap();
    paint(&mut c, json!([rect(20, 20, 30, 30)]));
    let before = c.to_project_bytes().unwrap();
    for args in [
        json!({"stroke":0}),
        json!({"stroke":2}),
        json!({"command_range":[2,1]}),
        json!({"stroke":1,"command_range":[1,1]}),
        json!({"target":[70,50,20,80]}),
        json!({"auto_place":true,"front":true}),
        json!({"apply":true,"center":[0,0]}),
        json!({"center":[150,50]}),
    ] {
        assert!(review(&mut c, args).is_err());
        assert_eq!(before, c.to_project_bytes().unwrap());
    }
    let r = review(&mut c, json!({"apply":true,"auto_place":true})).unwrap();
    assert_eq!(r["applied"], false);
    c.apply_commands(&[DrawCommand::ClearLayer]).unwrap();
    assert!(review(&mut c, json!({"stroke":1,"apply":true,"front":true})).is_err());
    c.undo(1).unwrap();
    assert_eq!(before, c.to_project_bytes().unwrap());
}

#[test]
fn sunset_correction_matches_example_and_leaves_other_pixels_alone() {
    let mut c = Canvas::new(640, 420, 72, Some("#FB9B70")).unwrap();
    let args: CurvesArgs =
        serde_json::from_str(include_str!("../../../../docs/examples/sunset.json")).unwrap();
    args.run(&mut c).unwrap();
    let before = c.render();
    let rev = c.revision;
    let p = review(&mut c, json!({"stroke":1,"auto_place":true})).unwrap();
    assert_eq!(c.revision, rev);
    assert_eq!(c.render(), before);
    let q = review(
        &mut c,
        json!({"stroke":1,"auto_place":true,"apply":true,"revision":rev}),
    )
    .unwrap();
    assert_eq!(p["after"], q["after"]);
    assert_eq!(q["before"]["covered_percent"], 82.48);
    assert_eq!(q["after"]["covered_percent"], 0.);
    let after = c.render();
    for (i, (old, new)) in before
        .chunks_exact(4)
        .zip(after.chunks_exact(4))
        .enumerate()
    {
        if !(368..477).contains(&(i % 640)) || !(24..239).contains(&(i / 640)) {
            assert_eq!(old, new);
        }
    }
    let png = image::load_from_memory(include_bytes!("../../../../docs/examples/sunset-after.png"))
        .unwrap();
    assert_eq!(&after, png.to_rgba8().as_raw());
}

#[test]
fn meadow_group_survives_reload_and_moves_only_the_left_flower() {
    let mut c = Canvas::new(320, 240, 72, None).unwrap();
    let args: CurvesArgs =
        serde_json::from_str(include_str!("../../../../docs/examples/meadow.json")).unwrap();
    let report = args.run(&mut c).unwrap();
    assert_eq!(report["stroke_count"], 251);
    assert_eq!(report["strokes"][4]["object_id"], "flower_left");
    assert_eq!(report["strokes"][4]["command_range"], json!([45, 45]));
    let mut c = Canvas::from_project_bytes(&c.to_project_bytes().unwrap()).unwrap();
    let before = json!(c.command_history());
    let preview = review(&mut c, json!({"object_id":"flower_left","center":[34,75]})).unwrap();
    assert_eq!(preview["command_ranges"], json!([[45, 45], [180, 232]]));
    assert!(preview.get("command_range").is_none());
    assert_eq!(json!(c.command_history()), before);
    let applied = review(&mut c,json!({"command_ranges":[[180,232],[45,45]],"center":[34,75],"revision":preview["revision"],"apply":true})).unwrap();
    assert_eq!(applied["applied"], true);
    assert_eq!(preview["after"], applied["after"]);
    for (i, cmd) in c.command_history().iter().enumerate() {
        assert_eq!(json!(cmd) != before[i], i == 44 || (179..232).contains(&i));
    }
    c.undo(1).unwrap();
    assert_eq!(json!(c.command_history()), before);
    c.redo(1).unwrap();
    assert_eq!(
        review(&mut c, json!({"object_id":"flower_left"})).unwrap()["before"],
        preview["after"]
    );
}

#[test]
fn recolor_meadow_matches_repainting_and_undoes_as_one_edit() {
    let meadow = include_str!("../../../../docs/examples/meadow.json");
    let draw = |input: &str| {
        let mut canvas = Canvas::new(256, 256, 72, Some("#FFF5DF")).unwrap();
        serde_json::from_str::<CurvesArgs>(input)
            .unwrap()
            .run(&mut canvas)
            .unwrap();
        canvas
    };
    let mut c = draw(meadow);
    let before = c.to_project_bytes().unwrap();
    let history = json!(c.command_history());
    let mut args = json!({"object_id":"flower_top"});
    let info = review(&mut c, args.clone()).unwrap();
    assert_eq!(info["before"]["base_colors"]["#E45831"], 14);
    args["recolor"] = json!({"from":"#e45831","to":"#3865D2"});
    let preview = review(&mut c, args.clone()).unwrap();
    assert_eq!(preview["applied"], false);
    assert_eq!(preview["changed_commands"], 14);
    assert_eq!(preview["after"]["base_colors"]["#3865D2"], 14);
    assert_eq!(before, c.to_project_bytes().unwrap());
    args["revision"] = preview["revision"].clone();
    args["apply"] = json!(true);
    let result = review(&mut c, args.clone()).unwrap();
    assert_eq!(result["applied"], true);
    assert_eq!(result["after"], preview["after"]);
    assert_eq!(result["command_ranges"], json!([[43, 43], [60, 120]]));
    for (i, cmd) in c.command_history().iter().enumerate() {
        assert_eq!(json!(cmd) != history[i], (59..73).contains(&i));
    }
    let expected = draw(&meadow.replace("#E45831", "#3865D2")).render();
    assert_eq!(c.render(), expected);
    let saved = c.to_project_bytes().unwrap();
    assert!(review(&mut c, args).is_err());
    assert_eq!(saved, c.to_project_bytes().unwrap());
    let mut reopened = Canvas::from_project_bytes(&saved).unwrap();
    assert_eq!(reopened.render(), expected);
    assert_eq!(
        review(&mut reopened, json!({"object_id":"flower_top"})).unwrap()["before"],
        result["after"]
    );
    c.undo(1).unwrap();
    assert_eq!(json!(c.command_history()), history);
    c.redo(1).unwrap();
    assert_eq!(c.render(), expected);
}

#[test]
fn recolor_only_matches_selected_base_colors_and_rejects_bad_edits() {
    let mut c = Canvas::new(100, 100, 72, None).unwrap();
    let mut a = rect(10, 10, 10, 10);
    a["color"] = json!("#AABBCC");
    paint(&mut c, json!([a, a, a]));
    let before = c.to_project_bytes().unwrap();
    let mut args = json!({"command_ranges":[[3,3],[1,1]], "apply":true,
        "recolor":{"from":"#abc","to":"#aabbcc"}});
    let same = review(&mut c, args.clone()).unwrap();
    assert_eq!(same["applied"], false);
    assert_eq!(same["changed_commands"], 0);
    for bad in [
        json!({"from":"#abc","to":"#红色"}),
        json!({"from":"#abc","to":"#00000000"}),
        json!({"from":"#000","to":"#fff"}),
        json!({"from":"#abc","to":"#fff","typo":true}),
    ] {
        args["recolor"] = bad;
        assert!(review(&mut c, args.clone()).is_err());
    }
    args["recolor"] = json!({"from":"#abc","to":"#fff"});
    for (key, value) in [
        ("center", json!([25, 25])),
        ("target", json!([0, 0, 60, 60])),
        ("front", json!(true)),
        ("auto_place", json!(true)),
        ("command_ranges", json!([[1, 2], [2, 3]])),
    ] {
        let mut bad = args.clone();
        bad[key] = value;
        assert!(review(&mut c, bad).is_err());
    }
    assert_eq!(before, c.to_project_bytes().unwrap());
    let edited = review(&mut c, args).unwrap();
    assert_eq!(edited["changed_commands"], 2);
    assert_eq!(edited["after"]["base_colors"]["#FFFFFF"], 2);
    assert_eq!(
        review(&mut c, json!({"stroke":2})).unwrap()["before"]["base_colors"]["#AABBCC"],
        1
    );
}

#[test]
fn recolor_handles_pen_colors_outside_the_palette_summary() {
    let mut c = Canvas::new(100, 100, 72, None).unwrap();
    let strokes: Vec<_> = (1..=17)
        .chain([17])
        .map(|n| {
            json!({"brush":"pen","width":2,"points":[[5,n*5],[90,n*5]],
               "color":format!("#0000{n:02X}")})
        })
        .collect();
    paint(&mut c, json!(strokes));
    let result = review(
        &mut c,
        json!({
            "command_range":[1,18], "recolor":{"from":"000010","to":"#001"}, "apply":true
        }),
    )
    .unwrap();
    let colors = result["before"]["base_colors"].as_object().unwrap();
    assert_eq!(result["before"]["base_color_count"], 17);
    assert_eq!(colors.len(), 16);
    assert_eq!(colors["#000011"], 2);
    assert!(!colors.contains_key("#000010"));
    assert_eq!(result["changed_commands"], 1);
    assert_eq!(result["after"]["base_color_count"], 16);
    assert_eq!(result["after"]["base_colors"]["#000011"], 3);
}

#[test]
fn intervening_opaque_mark_hides_only_the_earlier_half() {
    let mut c = Canvas::new(100, 100, 72, None).unwrap();
    let mut a = rect(10, 10, 10, 10);
    a["object_id"] = json!("pair");
    let mut b = rect(40, 10, 10, 10);
    b["object_id"] = json!("pair");
    paint(&mut c, json!([a, rect(5, 5, 50, 30), b]));
    let r = review(&mut c, json!({"object_id":"pair"})).unwrap();
    assert_eq!(r["before"]["covered_percent"], 50.);
    let original = c.to_project_bytes().unwrap();
    for args in [
        json!({"command_ranges":[]}),
        json!({"command_ranges":[[1,2],[2,3]]}),
        json!({"object_id":"unknown"}),
        json!({"object_id":"pair","stroke":1}),
        json!({"object_id":"pair","front":true,"apply":true}),
        json!({"object_id":"pair","center":[0,0],"apply":true}),
    ] {
        assert!(review(&mut c, args).is_err());
        assert_eq!(c.to_project_bytes().unwrap(), original);
    }
    review(&mut c, json!({"stroke":1,"front":true,"apply":true})).unwrap();
    assert_eq!(
        review(&mut c, json!({"object_id":"pair"})).unwrap()["command_range"],
        json!([2, 3])
    );
}
