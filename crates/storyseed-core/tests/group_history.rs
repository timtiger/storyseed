use storyseed_core::{Canvas, DrawCommand, Point};

fn triangle(color: &str) -> DrawCommand {
    DrawCommand::SmoothFill {
        vertices: vec![
            Point::new(1.5, 2., 1.),
            Point::new(17., 2., 1.),
            Point::new(5., 18., 1.),
        ],
        color: color.into(),
        opacity: 0.7,
    }
}

#[test]
fn failed_group_preserves_pixels_layers_revision_and_redo() {
    let mut c = Canvas::new(20, 20, 72, None).unwrap();
    let original_id = c.id.clone();
    c.apply_group(&[
        DrawCommand::LayerCreate {
            name: "ink".into(),
            opacity: 0.8,
        },
        triangle("#113377"),
    ])
    .unwrap();
    let before = c.render();
    let revision = c.revision;
    c.apply_group(&[triangle("#DD5511")]).unwrap();
    let after = c.render();
    assert_ne!(before, after);
    c.undo(1).unwrap();
    assert!(c
        .apply_group(&[
            DrawCommand::ClearLayer,
            DrawCommand::LayerSelect {
                layer: "base".into()
            },
            triangle("bad-color"),
        ])
        .is_err());
    assert_eq!(c.id, original_id);
    assert_eq!(c.active_layer, "ink");
    assert_eq!(c.revision, revision);
    assert_eq!(c.render(), before);
    c.redo(1).unwrap();
    assert_eq!(c.render(), after);
    c.undo(1).unwrap();
    c.apply_group(&[triangle("#552288"), triangle("#FFDD88")])
        .unwrap();
    let replacement = c.render();
    assert_ne!(replacement, after);
    assert_eq!(c.revision, revision + 1);
    c.redo(1).unwrap();
    assert_eq!(c.render(), replacement);
    let restored = Canvas::from_project_bytes(&c.to_project_bytes().unwrap()).unwrap();
    assert_eq!(restored.render(), replacement);
    c.undo(1).unwrap();
    assert_eq!(c.render(), before);
    c.undo(1).unwrap();
    assert!(c.render().iter().all(|&x| x == 0));
}

#[test]
fn groups_share_the_undo_limit_with_single_commands() {
    let mut c = Canvas::new(20, 20, 72, None).unwrap();
    let revision = c.revision;
    c.apply_group(&[]).unwrap();
    assert_eq!(c.revision, revision);
    for i in 0..105 {
        let cmd = triangle("#AA9922");
        if i % 2 == 0 {
            c.apply_group(&[cmd]).unwrap();
        } else {
            c.apply_commands(&[cmd]).unwrap();
        }
    }
    let pixels = c.render();
    c.undo(105).unwrap();
    assert_eq!(c.revision, revision + 5);
    c.redo(105).unwrap();
    assert_eq!(c.revision, revision + 105);
    assert_eq!(c.render(), pixels);
}
