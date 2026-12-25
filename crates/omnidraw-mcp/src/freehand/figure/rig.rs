//! Named joints compose an arbitrary figure. A part with two anchors
//! uses a similarity transform so widths follow the length of the bone.
use super::*;
use crate::freehand::Side;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Bone {
    /// Two or more joint names. Chains are drawn as connected straight segments.
    path: Vec<String>,
    /// Width in figure units. Default 4.
    width: Option<f32>,
    /// For a curved, tapered body give one diameter per joint instead of width.
    widths: Option<Vec<f32>>,
    color: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Part {
    /// Origin of this drawing. Use a name from local_anchors.
    at: String,
    /// Optional second anchor where [100,0] lands. Otherwise offsets use figure units.
    to: Option<String>,
    /// More destinations for the same strokes. Useful for paired wings and ears.
    #[serde(default)]
    copies: Vec<Placement>,
    /// Draw behind the figure instead of in front.
    #[serde(default)]
    behind: bool,
    /// Relative points may be negative. Give explicit widths for line brushes.
    strokes: Vec<Stroke>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Placement {
    at: String,
    to: Option<String>,
    /// Reflect the copy across the local x axis, before placement.
    #[serde(default)]
    flip: bool,
}

fn point(d: &Drawing, key: &str) -> Result<Pt> {
    d.joints
        .get(key)
        .copied()
        .ok_or_else(|| anyhow::anyhow!("unknown joint {key}, available: {:?}", d.joints.keys()))
}

pub(super) fn draw(args: &FigureArgs, d: &mut Drawing) -> Result<()> {
    ensure!(
        args.pose.is_none()
            && args.head_scale.is_none()
            && args.skin.is_none()
            && args.expression == Expression::Smile
            && [
                args.left_hand,
                args.right_hand,
                args.left_foot,
                args.right_foot
            ]
            .iter()
            .all(Option::is_none),
        "custom figures use joints to control their pose"
    );
    ensure!(
        (1..=64).contains(&args.joints.len()),
        "use 1 to 64 named joints"
    );
    for (key, p) in &args.joints {
        ensure!(
            !key.trim().is_empty() && key.len() <= 80 && p.iter().all(|v| (0.0..=100.).contains(v)),
            "use short joint names and points in 0..100"
        );
        d.joint(key, *p);
    }
    let guide = args.style == Style::Skeleton;
    for bone in &args.bones {
        ensure!(
            (2..=65).contains(&bone.path.len()),
            "bone path needs 2 to 65 names"
        );
        let points = bone
            .path
            .iter()
            .map(|key| point(d, key))
            .collect::<Result<Vec<_>>>()?;
        ensure!(
            points.windows(2).all(|p| p[0] != p[1]),
            "adjacent joints must be distinct"
        );
        let width = bone.width.unwrap_or(4.);
        ensure!(
            (0.0..=100.).contains(&width) && width > 0.,
            "bone width must be positive and at most 100"
        );
        let color = bone
            .color
            .as_deref()
            .or(args.color.as_deref())
            .unwrap_or(INK);
        ensure!(
            color.len() == 7
                && color.starts_with('#')
                && color[1..].bytes().all(|v| v.is_ascii_hexdigit()),
            "use a bone color like #154459"
        );
        if let Some(widths) = &bone.widths {
            ensure!(
                bone.width.is_none()
                    && widths.len() == points.len()
                    && widths.iter().all(|&w| w > 0. && w <= 100.),
                "use widths instead of width with one value in (0,100] per joint"
            );
            if !guide {
                ensure!(d.strokes.len() < 128, "reduce the number of strokes");
                let max = widths.iter().copied().fold(0., f32::max);
                d.strokes.push(Stroke {
                    brush: Brush::Pen,
                    curve: Some(Curve::Natural),
                    points,
                    pressure: Some(widths.iter().map(|w| w / max).collect()),
                    width: Some(max),
                    color: Some(color.into()),
                    ..Default::default()
                });
                continue;
            }
        }
        ensure!(
            d.strokes.len() + points.len() - 1 <= 128,
            "reduce the number of segments"
        );
        for pair in points.windows(2) {
            if guide {
                d.line("#345367", 0.95, pair);
            } else {
                d.line(color, width, pair);
            }
        }
    }
    if guide {
        for &p in args.joints.values() {
            d.oval("#CD4936", p, 1.05, 1.05);
        }
    }
    Ok(())
}

pub(super) fn attach(
    d: &mut Drawing,
    parts: Vec<Part>,
    mirror: bool,
    guide: bool,
    fit: bool,
) -> Result<()> {
    let mut behind = Vec::new();
    for part in parts {
        ensure!(!part.strokes.is_empty(), "part needs strokes");
        ensure!(
            part.copies.len() < 128
                && part.strokes.len() <= 128
                && d.strokes.len() + behind.len() + (1 + part.copies.len()) * part.strokes.len()
                    <= 128,
            "use at most 128 strokes including the figure and all copies"
        );
        ensure!(
            part.strokes.iter().all(|s| s.points.len() <= 256
                && s.corners.len() <= 256
                && s.pressure.as_ref().is_none_or(|v| v.len() <= 256)
                && s.repeat.is_none()),
            "use at most 256 points per part stroke and copies instead of repeat"
        );
        let first = Placement {
            at: part.at,
            to: part.to,
            flip: false,
        };
        for dest in std::iter::once(first).chain(part.copies) {
            let [x, y] = point(d, &dest.at)?;
            let [u, v] = if let Some(to) = dest.to {
                let [a, b] = point(d, &to)?;
                ensure!(a != x || b != y, "part needs two distinct anchors");
                [(a - x) / 100., (b - y) / 100.]
            } else {
                [1., 0.]
            };
            for mut stroke in part.strokes.iter().cloned() {
                ensure!(
                    stroke.brush == Brush::Fill || stroke.width.is_some(),
                    "give part strokes a width"
                );
                for p in &mut stroke.points {
                    let [a, b] = *p;
                    let b = if dest.flip { -b } else { b };
                    *p = [x + a * u - b * v, y + a * v + b * u];
                    ensure!(
                        p.iter().all(|n| (-0.001..=100.001).contains(n)
                            || (fit && (-1000.0..=1000.).contains(n))),
                        "part at {} leaves the frame, try fit content or shorten the offsets",
                        dest.at
                    );
                    if !fit {
                        *p = p.map(|n| n.clamp(0., 100.));
                    }
                }
                if let Some(width) = &mut stroke.width {
                    *width *= u.hypot(v);
                }
                if (mirror != dest.flip) && stroke.brush == Brush::Fur {
                    stroke.side = Some(if stroke.side == Some(Side::Right) {
                        Side::Left
                    } else {
                        Side::Right
                    });
                }
                if !guide {
                    if part.behind {
                        behind.push(stroke);
                    } else {
                        d.strokes.push(stroke);
                    }
                }
            }
        }
    }
    d.strokes.splice(..0, behind);
    Ok(())
}
