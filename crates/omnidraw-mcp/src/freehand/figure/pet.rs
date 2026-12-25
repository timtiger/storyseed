use super::*;

pub(super) fn draw(args: &FigureArgs, d: &mut Drawing) -> Result<()> {
    ensure!(
        args.pose.is_none_or(|p| p == Pose::Sit),
        "cat and fox use pose sit"
    );
    ensure!(
        args.head_scale.is_none()
            && args.skin.is_none()
            && [
                args.left_hand,
                args.right_hand,
                args.left_foot,
                args.right_foot
            ]
            .iter()
            .all(Option::is_none),
        "skin, head_scale and limb targets require subject person"
    );
    let fox = args.subject == Subject::Fox;
    let coat = args
        .color
        .as_deref()
        .unwrap_or(if fox { "#E36230" } else { "#546587" });
    let dark = if fox { "#8B362B" } else { "#343550" };
    let cx = 43.;
    for (key, p) in [
        ("head", [cx, 34.]),
        ("neck", [cx, 50.]),
        ("pelvis", [cx, 75.]),
        ("left_ear", [22., 7.]),
        ("right_ear", [64., 7.]),
        ("left_eye", [33., 34.]),
        ("right_eye", [53., 34.]),
        ("nose", [43., 40.]),
        ("left_paw", [35., 90.]),
        ("right_paw", [51., 90.]),
        ("tail_root", [57., 80.]),
        ("tail_tip", [86., 42.]),
    ] {
        d.joint(key, p);
    }
    if args.style == Style::Skeleton {
        d.skeleton(
            &[
                &["left_ear", "head", "right_ear"],
                &["head", "neck", "pelvis", "tail_root", "tail_tip"],
                &["left_paw", "neck", "right_paw"],
            ],
            [25., 18.],
        );
        return Ok(());
    }
    if fox {
        d.fill(
            coat,
            &[
                [49., 80.],
                [65., 69.],
                [75., 52.],
                [86., 42.],
                [91., 66.],
                [85., 81.],
                [68., 89.],
                [55., 87.],
            ],
            &[4],
        );
        d.fill(
            PAPER,
            &[
                [71., 61.],
                [75., 52.],
                [86., 42.],
                [91., 61.],
                [88., 67.],
                [86., 62.],
                [81., 66.],
                [79., 60.],
                [75., 64.],
            ],
            &[3, 5, 6, 7, 8, 9],
        );
    } else {
        d.line(
            coat,
            9.,
            &[[57., 80.], [78., 81.], [89., 66.], [84., 53.], [86., 42.]],
        );
        d.line(dark, 9., &[[84., 52.], [86., 44.]]);
        d.line(PAPER, 9., &[[86., 44.], [86., 42.]]);
    }
    d.oval(dark, [cx, 78.], 24., 14.);
    d.fill(
        coat,
        &[
            [cx, 41.],
            [58., 46.],
            [64., 74.],
            [60., 88.],
            [43., 91.],
            [26., 88.],
            [22., 74.],
            [28., 46.],
        ],
        &[],
    );
    d.fill(
        PAPER,
        &[
            [30., 50.],
            [56., 50.],
            [54., 64.],
            [51., 60.],
            [43., 75.],
            [35., 60.],
            [32., 65.],
        ],
        &[3, 4, 5, 6, 7],
    );
    for s in [-1., 1.] {
        let x = cx + s * 8.;
        d.line(dark, 1.1, &[[x + s * 6., 71.], [x + s * 5., 87.]]);
        d.oval(dark, [x, 90.5], 7.2, 4.35);
        d.oval(PAPER, [x, 90.], 6.9, 4.);
        d.line("#DAA680", 0.7, &[[x, 91.], [x, 93.]]);
        let p = |a: f32, b: f32| [cx + a * s, b];
        d.fill(coat, &[p(7., 22.), p(21., 7.), p(22., 32.)], &[2]);
        d.fill("#F49B80", &[p(12., 22.), p(20., 13.), p(20., 28.)], &[2]);
    }
    d.fill(
        coat,
        &[
            [cx, 16.],
            [61., 21.],
            [69., 36.],
            [72., 43.],
            [cx, 54.],
            [14., 43.],
            [17., 36.],
            [25., 21.],
        ],
        &[4, 6],
    );
    if fox {
        d.fill(
            PAPER,
            &[
                [14., 43.],
                [28., 39.],
                [cx, 44.],
                [58., 39.],
                [72., 43.],
                [cx, 54.],
            ],
            &[1, 3, 5],
        );
    } else {
        for x in [35., 43., 51.] {
            d.fill(
                dark,
                &[
                    [x - 2.6, 18.],
                    [x, if x == 43. { 28. } else { 25. }],
                    [x + 2.6, 18.],
                ],
                &[2],
            );
        }
    }
    for s in [-1., 1.] {
        let x = cx + 10. * s;
        if !fox {
            d.oval("#EFB951", [x, 34.], 4., 4.5);
        }
        d.eye(&args.expression, [x, 34.], 2.35);
        d.oval(PAPER, [cx + 4. * s, 43.], 5.5, 4.);
        for i in 0..2 {
            let y = 41. + i as f32 * 3.;
            d.line(
                INK,
                0.5,
                &[[cx + 17. * s, y], [cx + 32. * s, y + 5. * i as f32 - 2.]],
            );
        }
    }
    d.fill(INK, &[[39.8, 39.], [46.2, 39.], [cx, 42.]], &[]);
    if args.expression == Expression::Surprised {
        d.oval(INK, [cx, 45.], 1.8, 2.0);
    } else {
        d.line(
            INK,
            0.7,
            &[[38., 43.], [40., 44.5], [cx, 42.], [46., 44.5], [48., 43.]],
        );
    }
    Ok(())
}
