use super::*;

// Equal-length two-link inverse kinematics. Project out-of-reach targets to
// the reach circle. Use a stable fallback when the target is on the pivot.
fn solve(
    d: &mut Drawing,
    name: &str,
    root: Pt,
    target: Pt,
    length: f32,
    bend: f32,
) -> Result<(Pt, Pt)> {
    ensure!(
        target.iter().all(|v| (0.0..=100.).contains(v)),
        "{name} target must be in 0..100"
    );
    let dx = target[0] - root[0];
    let dy = target[1] - root[1];
    let dist = dx.hypot(dy);
    let (ux, uy) = if dist < 0.0001 {
        (0., 1.)
    } else {
        (dx / dist, dy / dist)
    };
    let reach = dist.clamp(length * 0.35, length * 2.);
    if reach != dist {
        d.adjusted.push(name.to_owned());
    }
    let end = [root[0] + ux * reach, root[1] + uy * reach];
    let half = reach / 2.;
    let h = (length * length - half * half).max(0.).sqrt() * bend;
    let mid = [root[0] + ux * half - uy * h, root[1] + uy * half + ux * h];
    Ok((mid, end))
}

fn mix(a: Pt, b: Pt, t: f32) -> Pt {
    std::array::from_fn(|i| a[i] + t * (b[i] - a[i]))
}

impl FigureArgs {
    pub(crate) fn hip_offset(gait: f32) -> f32 {
        // The projected hips narrow as the walker goes into three-quarter view.
        5. - 4. * gait
    }
}

pub(super) fn draw(args: &FigureArgs, d: &mut Drawing) -> Result<()> {
    let size = args.head_scale.unwrap_or(1.);
    ensure!(
        (0.75..=1.25).contains(&size),
        "head_scale must be 0.75 to 1.25"
    );
    let pose = args.pose.unwrap_or(Pose::Stand);
    let y = 2. + 18. * size;
    let shoulder = y + 10. * size + 3.;
    let hip = 56. + (size - 1.) * 6.;
    let leg = (92. - hip) / 2.;
    let arm = (hip - shoulder) * 0.26 + 8.25;
    let (hands, feet) = match pose {
        Pose::Stand => ([[-7., 27.], [7., 27.]], [[-3., 35.8], [3., 35.8]]),
        Pose::Wave => ([[-5., 27.], [20., -11.]], [[-6., 34.], [4., 35.]]),
        Pose::Stride => ([[19., 17.], [22., 12.]], [[-22., 26.], [22., 28.]]),
        Pose::Jump => ([[-19., -19.], [19., -19.]], [[-22., 19.], [20., 20.]]),
        Pose::Sit => anyhow::bail!("people can stand, wave, stride or jump"),
    };
    let head = [50. + 1.2 * args.turn, y + 2.2 * args.nod];
    let p = |x: f32, v: f32| [head[0] + x * size, head[1] + v * size];
    let feature = |x: f32, v: f32| p(x * (1. - 0.14 * args.turn.abs()) + 2.6 * args.turn, v);
    d.joint("head", head);
    d.joint("neck", [50., shoulder]);
    d.joint("pelvis", [50., hip]);
    for (i, side) in ["left", "right"].into_iter().enumerate() {
        let s = if i == 0 { -1. } else { 1. };
        let a = [50. + 8. * s, shoulder];
        let b = [50. + FigureArgs::hip_offset(args.gait) * s, hip];
        let hand = [args.left_hand, args.right_hand][i]
            .unwrap_or_else(|| std::array::from_fn(|k| a[k] + hands[i][k] * arm / 14.5));
        let hand = if hand[1] < 4. && hand[1] >= 0. {
            d.adjusted.push(format!("{side}_hand"));
            [hand[0], 4.]
        } else {
            hand
        };
        let foot = [args.left_foot, args.right_foot][i]
            .unwrap_or_else(|| std::array::from_fn(|k| b[k] + feet[i][k] * leg / 18.));
        let bend = if args.reach[i] > 0. {
            s * (1. - 2. * args.reach[i])
        } else if hand[1] < shoulder {
            -s
        } else {
            s
        };
        let (elbow, wrist) = solve(d, &format!("{side}_hand"), a, hand, arm, -bend)?;
        let (knee, ankle) = solve(
            d,
            &format!("{side}_foot"),
            b,
            foot,
            leg,
            if pose == Pose::Stride {
                -1.
            } else {
                -s + (s - args.turn) * args.gait
            },
        )?;
        for (key, p) in [
            ("shoulder", a),
            ("elbow", elbow),
            ("hand", wrist),
            ("hip", b),
            ("knee", knee),
            ("foot", ankle),
            ("eye", feature(s * 3.8, 1.)),
        ] {
            d.joint(format!("{side}_{key}"), p);
        }
    }
    if args.style == Style::Skeleton {
        d.skeleton(
            &[
                &["head", "neck", "pelvis"],
                &["neck", "left_shoulder", "left_elbow", "left_hand"],
                &["neck", "right_shoulder", "right_elbow", "right_hand"],
                &["pelvis", "left_hip", "left_knee", "left_foot"],
                &["pelvis", "right_hip", "right_knee", "right_foot"],
            ],
            [10. * size, 11. * size],
        );
        return Ok(());
    }
    let skin = args.skin.as_deref().unwrap_or("#EBAB7D");
    let coat = args.color.as_deref().unwrap_or("#177975");
    let red = args.hat.as_deref().unwrap_or("#DA5035");
    for (i, side) in ["left", "right"].into_iter().enumerate() {
        let joint = |name: &str| d.joints[&format!("{side}_{name}")];
        let [a, b, c] = [joint("hip"), joint("knee"), joint("foot")];
        let dir = if pose == Pose::Stride || i == 1 {
            1.
        } else {
            -1.
        };
        let dir = dir + (args.turn - dir) * args.gait;
        let pants = if i == 0 { "#28314A" } else { "#384763" };
        d.line(pants, 8.8, &[a, b]);
        d.line(pants, 7.1, &[b, c]);
        d.line("#69748A", 7.7, &[mix(c, b, 0.1), mix(c, b, 0.15)]);
        d.oval(INK, [c[0] + dir * 1.7, c[1] + 2.], 5.6, 2.45);
        // The sole keeps its width as the toe swivels through the front view.
        let trim = |x: f32| [c[0] + (dir * 1.5 + x), c[1] + 3.4];
        let outer = if i == 0 && pose != Pose::Stride {
            -4.5
        } else {
            4.5
        };
        d.line(red, 0.95, &[trim(-outer), trim(outer)]);
    }
    // Scarf ends move with the shoulder line.
    d.fill(
        "#B73330",
        &[
            [48., shoulder],
            [32., shoulder + 1.],
            [20., shoulder - 4.],
            [23., shoulder + 1.],
            [19., shoulder + 4.],
            [32., shoulder + 7.],
            [47., shoulder + 4.],
        ],
        &[3, 4, 5],
    );
    d.fill(
        coat,
        &[
            [40., shoulder],
            [50., shoulder - 3.],
            [60., shoulder],
            [60., shoulder + 12.],
            [63., hip + 2.],
            [50., hip + 4.],
            [37., hip + 2.],
            [40., shoulder + 12.],
        ],
        &[5, 7],
    );
    let seam = 50. + 3. * args.turn;
    d.line("#135262", 0.68, &[[seam, shoulder + 1.], [seam, hip + 3.]]);
    for i in 0..3 {
        d.oval(
            "#FFD383",
            [
                seam + 1.7,
                shoulder + (hip - shoulder) * (0.38 + 0.23 * i as f32),
            ],
            0.85,
            0.85,
        );
    }
    for x in [43., 57.] {
        d.line("#12505B", 1.45, &[[x - 2., hip - 6.], [x + 2., hip - 6.]]);
    }
    for (i, side) in ["left", "right"].into_iter().enumerate() {
        let [a, b, c] = ["shoulder", "elbow", "hand"].map(|key| d.joints[&format!("{side}_{key}")]);
        let open = args.reach[i];
        let cuff = open * 0.14;
        d.line(coat, 8.1, &[a, b]);
        d.line(coat, 7.4, &[b, mix(c, b, 0.21 + cuff)]);
        d.line(
            "#12505B",
            7.7,
            &[mix(c, b, 0.25 + cuff), mix(c, b, 0.19 + cuff)],
        );
        // At full reach the hand anchor marks the inside edge of the palm.
        // Keep both hands visible when the actors share that point.
        let inward = if i == 0 { 1. } else { -1. };
        let palm = [c[0] + inward * open * 1.9, c[1] - 1.15 * open];
        d.oval(skin, palm, 3.2 - 0.25 * open, 3.7 + 0.85 * open);
        d.oval(skin, [palm[0] + inward * 2.6, c[1]], 1.6, 1.7);
        if open > 0.94 && palm[1] > 11. {
            let x = palm[0];
            let y = palm[1];
            d.line("#FFE591", 0.95, &[[x, y - 6.5], [x + inward, y - 9.5]]);
            d.line(
                "#FFF4CA",
                0.85,
                &[[x + 3.8 * inward, y - 4.5], [x + 6.2 * inward, y - 6.5]],
            );
        }
    }
    d.oval(red, [50., shoulder - 1.], 10., 4.7);
    d.line(
        "#FC9961",
        0.95,
        &[
            [42., shoulder - 1.],
            [50., shoulder + 1.5],
            [58., shoulder - 1.],
        ],
    );
    // Facial distances all share the same head scale.
    d.oval(INK, p(0., -1.), 11. * size, 10.7 * size);
    for s in [-1., 1.] {
        d.oval(skin, p(9.5 * s, 1.), 1.8 * size, 2.25 * size);
    }
    d.oval(skin, p(0., 0.), 9.7 * size, 10. * size);
    d.fill(
        INK,
        &[
            p(-10., 2.),
            p(-10., -6.),
            p(-5., -10.),
            p(4., -11.),
            p(10., -6.),
            p(10., 2.),
            p(6., -4.),
            p(1., -1.),
            p(2., -4.),
            p(-6., -1.),
            p(-5., -3.),
        ],
        &[1, 6, 7, 8, 9, 10, 11],
    );
    for s in [-1., 1.] {
        d.eye(&args.expression, feature(3.8 * s, 1.), size);
        d.oval(
            "#E68064",
            feature(6. * s, 3.5 - args.mood * 0.4),
            1.45 * size,
            0.77 * size,
        );
        if args.mood.abs() > 0.01 {
            d.line(
                INK,
                0.58 * size * args.mood.abs(),
                &[
                    feature(2.4 * s, -1.6 + args.mood.min(0.) * 0.8),
                    feature(3.8 * s, -1.55 - args.mood.max(0.) * 0.8),
                    feature(5.1 * s, -1.2 - args.mood.min(0.) * 0.45),
                ],
            );
        }
    }
    if let Some(level) = args.mouth.filter(|&n| n > 0) {
        let open = f32::from(level) / 8.;
        let wide = 1.75 + 0.65 * open + 0.45 * args.mood;
        let depth = 0.36 + 1.60 * open;
        let center = 4.65 + 0.6 * open;
        d.oval("#482337", feature(0., center), wide * size, depth * size);
        if level >= 3 {
            d.oval(
                "#E77971",
                feature(0., center + 0.5 * depth),
                wide * size * 0.66,
                depth * size * 0.32,
            );
        }
    } else if args.mouth.is_none() && args.expression == Expression::Surprised {
        d.oval(INK, feature(0., 5.), size, 1.5 * size);
    } else {
        let w = 1.8 + 1.3 * args.mood.max(0.);
        let corner = 4.4 - 0.9 * args.mood;
        d.line(
            INK,
            0.55 * size,
            &[
                feature(-w, corner),
                feature(0., 5.35 + args.mood * 0.5),
                feature(w, corner),
            ],
        );
    }
    d.oval(red, p(0., -8.4), 10.7 * size, 6.6 * size);
    d.oval("#FFB760", p(3., -15.), 2.55 * size, 2.55 * size);
    d.line(
        "#F76D3E",
        3.5 * size,
        &[p(-10., -5.), p(-2., -7.), p(10., -7.)],
    );
    Ok(())
}
