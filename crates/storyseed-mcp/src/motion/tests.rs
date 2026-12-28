use super::*;

fn meeting() -> Value {
    json!({"fps":24,"frames":120,"actors":[
        {"id":"a","x":22,"height":72,"ground":86,"hat":"#1A8481","facing":"left","actions":[
            {"kind":"turn","start":0,"end":10,"facing":"right"},
            {"kind":"walk","start":12,"end":60,"to":38,"steps":4},
            {"kind":"worried","start":1,"end":18},
            {"kind":"nod","start":60,"end":73},
            {"kind":"grin","start":76,"end":111}]},
        {"id":"b","x":78,"height":72,"ground":86,"mirror":true,"actions":[
            {"kind":"walk","start":12,"end":60,"to":62},
            {"kind":"blink","start":70,"end":73}]}
    ],"high_fives":[{"actors":["a","b"],"start":76,"end":112}]})
}

#[test]
fn switching_back_to_the_first_take_restores_contact_frames() -> Result<()> {
    let canvas = Canvas::new(576, 324, 72, None)?;
    let mut raw = meeting();
    raw["lights"] = json!([{"at":[30,40],"radius":15,"start":12,"end":36,"fade":12}]);
    let mut t: Timeline = serde_json::from_value(raw)?;
    t.validate(&canvas)?;
    let original = serde_json::to_value(&t)?;
    for (old, new) in [(4., 3.), (3., 3.25), (3.25, 4.)] {
        t.retime(0., old, new)?;
        t.validate(&canvas)?;
        t = serde_json::from_slice(&serde_json::to_vec(&t)?)?;
    }
    assert_eq!(serde_json::to_value(t)?, original);
    Ok(())
}

#[test]
fn walk_plants_feet_then_meets_the_other_palm() -> Result<()> {
    let canvas = Canvas::new(576, 324, 72, None)?;
    let t: Timeline = serde_json::from_value(meeting())?;
    let shot = Shot::new(&canvas, &t)?;
    let sample = |i| -> Result<_> { shot.render(i, &shot.poses(i)?) };
    let middle = sample(94)?;
    let pos =
        |a: &Value, actor: &str, joint: &str, axis: usize| a[actor][joint][axis].as_f64().unwrap();
    for axis in 0..2 {
        assert!(
            (pos(&middle.1, "a", "right_hand", axis) - pos(&middle.1, "b", "right_hand", axis))
                .abs()
                < 0.002
        );
    }
    let start = sample(0)?.1;
    for i in 76..112 {
        let a = sample(i)?.1;
        assert!(
            pos(&a, "a", "right_hand", 0) <= pos(&a, "b", "right_hand", 0) + 0.002,
            "hands crossed on frame {i}"
        );
    }
    let facing = sample(11)?.1;
    assert!(pos(&start, "a", "right_eye", 0) < pos(&facing, "a", "right_eye", 0) - 6.);
    let expected = 324. * (0.86 - 0.0445 * 0.72);
    let mut prev = facing;
    for i in 12..=60 {
        let a = sample(i)?.1;
        for id in ["a", "b"] {
            assert!(
                ["left_foot", "right_foot"]
                    .iter()
                    .any(|foot| (pos(&a, id, foot, 1) - expected).abs() < 0.002
                        && (pos(&a, id, foot, 0) - pos(&prev, id, foot, 0)).abs() < 0.002),
                "{id} lost support on frame {i}"
            );
        }
        prev = a;
    }
    assert!((pos(&prev, "a", "pelvis", 0) - 0.38 * 576.).abs() < 0.002);
    let nod = sample(66)?.1;
    assert!(pos(&nod, "a", "head", 1) > pos(&prev, "a", "head", 1) + 2.);
    assert_eq!(middle.0.render(), sample(94)?.0.render());
    assert_eq!(prev["a"]["pelvis"], sample(119)?.1["a"]["pelvis"]);
    Ok(())
}

#[test]
fn walking_stride_does_not_collapse_at_double_support() -> Result<()> {
    let canvas = Canvas::new(576, 324, 72, None)?;
    for mirror in [false, true] {
        for (start, end) in [(22., 38.), (78., 62.)] {
            for steps in [3, 4] {
                let mut actor = meeting()["actors"][0].clone();
                actor["mirror"] = json!(mirror);
                actor["x"] = json!(start);
                actor["actions"] =
                    json!([{"kind":"walk","start":0,"end":48,"to":end,"steps":steps}]);
                let timeline =
                    serde_json::from_value(json!({"fps":24,"frames":49,"actors":[actor]}))?;
                let shot = Shot::new(&canvas, &timeline)?;
                for beat in 1..steps {
                    let p = &shot.poses(beat * 48 / steps)?[0];
                    let width = (p.feet[0][0] - p.feet[1][0]).abs();
                    assert!(
                        (9.0..=29.0).contains(&width),
                        "{beat}/{steps} landed {width} apart"
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
fn both_palms_remain_visible_at_contact() -> Result<()> {
    let mut t: Timeline = serde_json::from_value(meeting())?;
    t.actors[0].skin = Some("#F8B659".into());
    t.actors[1].skin = Some("#8A5933".into());
    let canvas = Canvas::new(576, 324, 72, None)?;
    let shot = Shot::new(&canvas, &t)?;
    let (image, anchors) = shot.render(94, &shot.poses(94)?)?;
    let pixels = image.render();
    let [x, y]: [f32; 2] = serde_json::from_value(anchors["a"]["right_hand"].clone())?;
    for (px, color) in [(x - 5., [248, 182, 89]), (x + 5., [138, 89, 51])] {
        let index = ((y - 7.) as usize * 576 + px as usize) * 4;
        assert_eq!(&pixels[index..index + 3], &color);
    }
    Ok(())
}

#[test]
fn effects_use_the_same_beats_as_pose_sampling() -> Result<()> {
    let canvas = Canvas::new(576, 324, 72, None)?;
    let mut raw = meeting();
    raw["foley"] = json!({"step":0.7,"clap":0.8,"landing":0.6});
    raw["actors"][1]["actions"][0]["steps"] = json!(4);
    raw["actors"][1]["actions"][0]["end"] = json!(59);
    raw["actors"][0]["actions"][1]["end"] = json!(59);
    raw["actors"][0]["actions"][0] = json!({"kind":"jump","start":0,"end":12});
    let t: Timeline = serde_json::from_value(raw.clone())?;
    let shot = Shot::new(&canvas, &t)?;
    let pcm = shot.effects().unwrap();
    assert_eq!(pcm.len(), 5 * 48000);
    assert_eq!(pcm, shot.effects().unwrap());
    let sounds = |frame: usize| {
        pcm[frame * 2000..(frame + 1) * 2000]
            .iter()
            .any(|s| s.unsigned_abs() > 64)
    };
    for f in [9, 24, 36, 48, 59, 94] {
        assert!(sounds(f), "missing contact {f}");
    }
    for f in [0, 8, 23, 35, 47, 58, 93, 119] {
        assert!(!sounds(f), "early contact {f}");
    }
    raw["foley"]["step"] = json!(1.5);
    assert!(serde_json::from_value::<Timeline>(raw)?
        .validate(&canvas)
        .is_err());
    assert!(Shot::new(&canvas, &hello())?.effects().is_none());
    Ok(())
}

#[test]
fn performance_tracks_retime_and_reject_unsafe_motion() -> Result<()> {
    let canvas = Canvas::new(576, 324, 72, None)?;
    let mut t: Timeline = serde_json::from_value(meeting())?;
    t.retime(0.5, 2., 2.5)?;
    t.validate(&canvas)?;
    let shifted = serde_json::to_value(&t)?;
    assert_eq!(shifted["actors"][0]["actions"][1]["end"], 72);
    assert_eq!(shifted["high_fives"][0]["start"], 88);
    for (pointer, bad) in [
        ("/actors/0/actions/1/to", json!(1)),
        ("/actors/0/actions/1/to", json!(22)),
        ("/actors/0/actions/1/steps", json!(1)),
        ("/actors/0/actions/1/steps", json!(50)),
        ("/actors/0/actions/1/end", json!(17)),
        ("/actors/0/actions/0/end", json!(18)),
        ("/actors/0/actions/3/end", json!(61)),
        ("/actors/0/hat", json!("#BAD")),
        ("/high_fives/0/actors/1", json!("a")),
        ("/high_fives/0/actors/1", json!("unknown")),
        ("/high_fives/0/start", json!(22)),
        ("/high_fives/0/end", json!(130)),
        ("/high_fives/0/end", json!(78)),
        ("/actors/1/actions/0/to", json!(75)),
        ("/actors/1/actions/0/to", json!(39)),
        (
            "/high_fives",
            json!([meeting()["high_fives"][0], meeting()["high_fives"][0]]),
        ),
    ] {
        let mut raw = meeting();
        *raw.pointer_mut(pointer).unwrap() = bad;
        assert!(
            serde_json::from_value::<Timeline>(raw)?
                .validate(&canvas)
                .is_err(),
            "{pointer}"
        );
    }
    Ok(())
}

fn hello() -> Timeline {
    serde_json::from_value(json!({"fps":24,"frames":96,"actors":[{
        "id":"guest", "x":25, "ground":92, "height":75, "color":"#4E5291",
        "actions":[{"kind":"wave","start":6,"end":90,"cycles":3},
                   {"kind":"blink","start":31,"end":34}]
    }]}))
    .unwrap()
}

#[test]
fn camera_projects_actor_anchors_and_lamp_cues_follow_edits() -> Result<()> {
    let mut t = hello();
    let canvas = Canvas::new(576, 324, 72, Some("#101020"))?;
    t.camera = Some(serde_json::from_value(
        json!({"from":1,"to":1.2,"anchor":[50,50]}),
    )?);
    t.lights =
        serde_json::from_value(json!([{"at":[75,50],"radius":10,"start":24,"end":48,"fade":3}]))?;
    let shot = Shot::new(&canvas, &t)?;
    let sample = |f| -> Result<_> { shot.render(f, &shot.poses(f)?) };
    let (a, anchors) = sample(0)?;
    let (_, zoom) = sample(95)?;
    let x = |v: &Value| v["guest"]["left_foot"][0].as_f64().unwrap();
    assert!((x(&zoom) - (288. + (x(&anchors) - 288.) * 1.2)).abs() < 0.002);
    let at = (162 * 576 + 440) * 4;
    assert!(sample(36)?.0.render()[at] > 180);
    assert!(a.render()[at] < 50 && sample(60)?.0.render()[at] < 50);
    assert_eq!(sample(36)?.0.render(), sample(36)?.0.render());
    t.retime(0., 1., 1.5)?;
    assert_eq!((t.lights[0].start, t.lights[0].end), (36, 60));
    t.camera = Some(serde_json::from_value(
        json!({"from":0,"to":1,"anchor":[0,0]}),
    )?);
    assert!(t.validate(&canvas).is_err());
    t.camera = None;
    t.lights[0].fade = u32::MAX;
    assert!(t.validate(&canvas).is_err());
    Ok(())
}

#[test]
fn seek_preserves_feet_and_pixels() -> Result<()> {
    let canvas = Canvas::new(576, 324, 72, None)?;
    let shot = Shot::new(&canvas, &hello())?;
    let render = |frame| -> Result<_> {
        let (c, a) = shot.render(frame, &shot.poses(frame)?)?;
        Ok((c.render(), a["guest"].clone()))
    };
    let (mid, raised) = render(36)?;
    let (start, rest) = render(0)?;
    for foot in ["left_foot", "right_foot"] {
        assert!(rest[foot].is_array());
        assert_eq!(raised[foot], rest[foot]);
    }
    assert_ne!(raised["right_hand"], rest["right_hand"]);
    assert_ne!(mid, start);
    assert_eq!(mid, render(36)?.0);
    assert_eq!(start, render(95)?.0);
    assert!(render(96).is_err());
    assert!(canvas.command_history().is_empty());
    Ok(())
}

#[test]
fn isolated_edit_and_jump_contact() -> Result<()> {
    let a = hello().actors.remove(0);
    let mut b = a.clone();
    b.actions[0] = Action::Wave {
        start: 6,
        end: 90,
        cycles: 2,
    };
    for f in 0..96 {
        if !(6..90).contains(&f) {
            assert_eq!(a.at(f), b.at(f));
        }
        assert_eq!(a.at(f).expression == "closed", (31..34).contains(&f));
    }
    // The two trajectories can cross at individual frames. Count full swings
    // during the raised interval rather than sampling a single instant.
    let swings = |actor: &Actor| {
        let x: Vec<_> = (18..=78).map(|f| actor.at(f).right[0]).collect();
        x.windows(3).filter(|w| w[0] < w[1] && w[1] >= w[2]).count()
    };
    assert_eq!(swings(&a), 3);
    assert_eq!(swings(&b), 2);
    b.actions = vec![Action::Jump { start: 0, end: 32 }];
    for f in 0..=32 {
        let p = b.at(f);
        let feet = p.lift + p.tuck / 100.;
        if (9..24).contains(&f) {
            assert!(feet > 0.);
        } else {
            assert!(feet.abs() < 1e-6);
        }
    }
    Ok(())
}

#[test]
fn invalid_tracks_are_rejected() -> Result<()> {
    let c = Canvas::new(640, 360, 72, None)?;
    let mut t = hello();
    t.validate(&c)?;
    assert!(t.validate(&Canvas::new(641, 360, 72, None)?).is_err());
    for action in [
        Action::Jump { start: 25, end: 49 },
        Action::Wave {
            start: 0,
            end: 96,
            cycles: u32::MAX,
        },
        Action::Blink { start: 30, end: 35 },
        Action::Blink { start: 34, end: 34 },
        Action::Surprise { start: 95, end: 97 },
    ] {
        t.actors[0].actions.push(action);
        assert!(t.validate(&c).is_err());
        t.actors[0].actions.pop();
    }
    t.actors.push(t.actors[0].clone());
    assert!(t.validate(&c).is_err());
    t.actors[1].id = "friend".into();
    t.actors[1].x = 1.;
    assert!(t.validate(&c).is_err());
    Ok(())
}

#[test]
fn wave_targets_are_continuous() -> Result<()> {
    let mut actor = hello().actors.remove(0);
    actor.x = 50.;
    actor.height = 25.;
    let mut previous: Option<Value> = None;
    for f in 0..96 {
        let mut canvas = Canvas::new(320, 320, 72, None)?;
        let anchors = actor.paint(&actor.at(f), &mut canvas)?;
        if let Some(last) = previous {
            for joint in ["left_foot", "right_foot", "right_elbow", "right_hand"] {
                let [x, y]: [f32; 2] = serde_json::from_value(anchors[joint].clone())?;
                let [px, py]: [f32; 2] = serde_json::from_value(last[joint].clone())?;
                let limit = if joint.ends_with("foot") { 0. } else { 8. };
                assert!((x - px).hypot(y - py) <= limit, "{joint} jumped at {f}");
            }
        }
        previous = Some(anchors);
    }
    Ok(())
}
