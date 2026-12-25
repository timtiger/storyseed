//! Small declarative front end. Resolve in world units, then fit the whole scene once.
mod curves;
mod ink;
use anyhow::{bail, ensure, Context, Result};
use ink::{Pen, Style};
use storyseed_core::{Canvas, DrawCommand, Point};
use rmcp::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SceneArgs {
    pub composition_id: String,
    /// One scene, drawn together. Use rect/ellipse/triangle OR mix box, sphere, cylinder, cone. No coordinates needed.
    objects: Vec<Object>,
    /// Compute positions without changing the canvas. Default false.
    #[serde(default)]
    preview_only: bool,
    /// For 3D only. View from above and the right (default) or left.
    view: Option<View>,
    /// Empty border in pixels. Default 8% of the shorter side.
    padding: Option<f64>,
    /// fill (default), ink for outlines or hatch for shaded line art.
    #[serde(default)]
    style: Style,
    /// Pen color for ink/hatch. Default #243044.
    ink_color: Option<String>,
    /// Pen width in pixels (0.5 to 32). Default scales with the canvas.
    line_width: Option<f32>,
}

#[derive(Debug, Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum View {
    #[serde(alias = "左")]
    Left,
    #[serde(alias = "右")]
    Right,
}

#[derive(Debug, Deserialize, JsonSchema, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Shape {
    #[serde(alias = "矩形", alias = "rectangle")]
    Rect,
    #[serde(alias = "圆", alias = "椭圆", alias = "circle")]
    Ellipse,
    #[serde(alias = "三角形")]
    Triangle,
    #[serde(alias = "长方体", alias = "方块", alias = "cube")]
    Box,
    #[serde(alias = "球", alias = "球体", alias = "ball")]
    Sphere,
    #[serde(alias = "圆柱", alias = "圆柱体")]
    Cylinder,
    #[serde(alias = "圆锥", alias = "圆锥体")]
    Cone,
}

impl Shape {
    fn solid(self) -> bool {
        !matches!(self, Self::Rect | Self::Ellipse | Self::Triangle)
    }
}

#[derive(Debug, Deserialize, JsonSchema, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Relation {
    #[serde(alias = "上方", alias = "on")]
    Above,
    #[serde(alias = "下方")]
    Below,
    #[serde(alias = "左边", alias = "left")]
    LeftOf,
    #[serde(alias = "右边", alias = "right")]
    RightOf,
    #[serde(alias = "居中")]
    Center,
    #[serde(alias = "前方")]
    InFrontOf,
    #[serde(alias = "后方")]
    Behind,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Object {
    /// Unique name, e.g. table. Defaults to item1, item2, ...
    id: Option<String>,
    /// Defaults to rect, or inherits the first shape. 矩形 / 椭圆 / 长方体 / 球 / 圆柱 / 圆锥.
    shape: Option<Shape>,
    /// Relative units. Defaults to 1.
    width: Option<f64>,
    /// Defaults to width.
    height: Option<f64>,
    /// 3D only. Defaults to width.
    depth: Option<f64>,
    /// Default right_of. above with gap 0 rests on target. 上方 / 下方 / 左边 / 右边 / 居中 / 前方 / 后方.
    relation: Option<Relation>,
    /// ID to position against. Defaults to previous object.
    target: Option<String>,
    /// Edge spacing in relative units. Default 0.
    gap: Option<f64>,
    /// Additional offset right in world units.
    dx: Option<f64>,
    /// Additional offset up in world units.
    dy: Option<f64>,
    /// Additional offset toward the front (3D only).
    dz: Option<f64>,
    /// Optional #RRGGBB. Otherwise uses a built-in palette.
    color: Option<String>,
}

type V = [f64; 3];
type XY = [f64; 2];
struct Item {
    id: String,
    shape: Shape,
    size: V,
    center: V,
    color: [u8; 3],
}

const COLORS: [[u8; 3]; 6] = [
    [53, 117, 161],
    [225, 119, 76],
    [48, 157, 138],
    [235, 181, 75],
    [130, 103, 174],
    [192, 81, 107],
];

fn resolve(objects: &[Object]) -> Result<Vec<Item>> {
    ensure!(
        (1..=128).contains(&objects.len()),
        "provide 1 to 128 objects"
    );
    let first = objects[0].shape.unwrap_or(Shape::Rect);
    let solid = first.solid();
    let mut ids = HashMap::new();
    let mut items = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        let id = o.id.clone().unwrap_or_else(|| format!("item{}", i + 1));
        ensure!(
            !id.trim().is_empty() && ids.insert(id.clone(), i).is_none(),
            "use unique non-empty ids; check '{id}'"
        );
        let shape = o.shape.unwrap_or(first);
        ensure!(
            shape.solid() == solid,
            "{id}: use 3D shapes for perspective or rect/ellipse/triangle for flat drawings"
        );
        ensure!(
            solid || (o.depth.is_none() && o.dz.is_none()),
            "{id}: depth and dz require 3D shapes"
        );
        let w = o.width.unwrap_or(1.);
        let size = [
            w,
            o.height.unwrap_or(w),
            if solid { o.depth.unwrap_or(w) } else { 0. },
        ];
        ensure!(
            size[..if solid { 3 } else { 2 }]
                .iter()
                .all(|x| (0.001..=1e6).contains(x)),
            "{id}: use dimensions from 0.001 to 1000000"
        );
        let center = [o.dx.unwrap_or(0.), o.dy.unwrap_or(0.), o.dz.unwrap_or(0.)];
        ensure!(
            center.iter().all(|x| x.abs() <= 1e6),
            "{id}: offsets must be within +/-1000000"
        );
        let mut color = COLORS[i % COLORS.len()];
        if let Some(s) = &o.color {
            let hex = s.strip_prefix('#').unwrap_or(s);
            ensure!(
                hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()),
                "{id}: try color #336699"
            );
            for (k, c) in color.iter_mut().enumerate() {
                *c = u8::from_str_radix(&hex[k * 2..k * 2 + 2], 16)?;
            }
        }
        items.push(Item {
            id,
            shape,
            size,
            center,
            color,
        });
    }
    let mut done = vec![false; items.len()];
    while done.contains(&false) {
        let mut progress = false;
        for (i, o) in objects.iter().enumerate() {
            if done[i] {
                continue;
            }
            let id = &items[i].id;
            let target=match &o.target{
                Some(name)=>Some(*ids.get(name).with_context(||format!("{id}: unknown target '{name}'; use an object id or omit target for previous"))?),
                None=>i.checked_sub(1),
            };
            if let Some(j) = target {
                if !done[j] {
                    continue;
                }
                let gap = o.gap.unwrap_or(0.);
                ensure!((0.0..=1e6).contains(&gap), "{id}: gap must be 0 to 1000000");
                let (axis, sign) = match o.relation.unwrap_or(Relation::RightOf) {
                    Relation::RightOf => (0, 1.),
                    Relation::LeftOf => (0, -1.),
                    Relation::Above => (1, 1.),
                    Relation::Below => (1, -1.),
                    Relation::InFrontOf => (2, 1.),
                    Relation::Behind => (2, -1.),
                    Relation::Center => {
                        ensure!(gap == 0., "{id}: remove gap for center");
                        (0, 0.)
                    }
                };
                ensure!(
                    solid || axis != 2,
                    "{id}: in_front_of and behind require 3D shapes"
                );
                let mut c = items[j].center;
                c[axis] += sign * ((items[i].size[axis] + items[j].size[axis]) / 2. + gap);
                for (v, d) in items[i].center.iter_mut().zip(c) {
                    *v += d;
                }
            } else {
                ensure!(
                    o.relation.is_none() && o.gap.is_none(),
                    "{id}: first object needs no relation or gap; remove them or specify target"
                );
            }
            done[i] = true;
            progress = true;
        }
        if !progress {
            let i = done.iter().position(|v| !*v).unwrap();
            bail!(
                "cyclic targets near '{}'; remove the first object's target and relation",
                items[i].id
            );
        }
    }
    Ok(items)
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

struct Camera {
    origin: V,
    distance: f64,
    side: f64,
}
impl Camera {
    fn eye(&self) -> V {
        std::array::from_fn(|k| {
            self.origin[k] + self.distance * [2. * self.side, 2., 4.][k] / 24_f64.sqrt()
        })
    }

    fn project(&self, p: V) -> XY {
        let v: V = std::array::from_fn(|k| p[k] - self.origin[k]);
        if self.distance == 0. {
            return [v[0], -v[1]];
        }
        // Orthonormal camera basis. Eye is outside all three scene slabs.
        let s = self.side;
        let d = self.distance - dot(v, [2. * s, 2., 4.]) / 24_f64.sqrt();
        [
            dot(v, [2., 0., -s]) / 5_f64.sqrt() / d,
            -dot(v, [-s, 5., -2.]) / 30_f64.sqrt() / d,
        ]
    }
}

impl Item {
    fn point(&self, mask: usize) -> V {
        std::array::from_fn(|k| {
            self.center[k] + self.size[k] * if mask & (1 << k) == 0 { -0.5 } else { 0.5 }
        })
    }
}

// For disjoint boxes every separating axis orders a potential common camera ray.
// Opposing orders mean no ray can hit both. Reject ambiguous intersections.
fn order(items: &[Item], side: f64) -> Result<Vec<usize>> {
    let mut deps = vec![vec![]; items.len()];
    for (i, a) in items.iter().enumerate() {
        for (j, b) in items[..i].iter().enumerate() {
            let mut near = false;
            let mut far = false;
            for (k, sign) in [side, 1., 1.].into_iter().enumerate() {
                let d = (a.center[k] - b.center[k]) * sign;
                let limit = (a.size[k] + b.size[k]) / 2. - 1e-7;
                near |= d >= limit;
                far |= d <= -limit;
            }
            match (near, far) {
                (true, false) => deps[i].push(j),
                (false, true) => deps[j].push(i),
                (false, false) => bail!(
                    "bounding boxes '{}' and '{}' intersect; adjust relation, gap or offsets",
                    a.id,
                    b.id
                ),
                _ => {}
            }
        }
    }
    let mut done = vec![false; items.len()];
    let mut result = Vec::new();
    while result.len() < items.len() {
        let i = (0..items.len())
            .find(|&i| !done[i] && deps[i].iter().all(|&j| done[j]))
            .context("cyclic box occlusion; separate boxes or simplify scene")?;
        done[i] = true;
        result.push(i);
    }
    Ok(result)
}

fn shade(rgb: [u8; 3], factor: f64) -> String {
    let [r, g, b] = rgb.map(|c| (c as f64 * factor).round() as u8);
    format!("#{r:02X}{g:02X}{b:02X}")
}

impl SceneArgs {
    pub fn run(&self, canvas: &mut Canvas) -> Result<Value> {
        let items = resolve(&self.objects)?;
        let solid = items[0].shape.solid();
        ensure!(
            solid || self.view.is_none(),
            "view only applies to 3D scenes"
        );
        let w = canvas.width as f64;
        let h = canvas.height as f64;
        let pad = self.padding.unwrap_or(w.min(h) * 0.08);
        ensure!(
            pad >= 0. && 2. * pad < w.min(h),
            "padding must be nonnegative and less than half the shorter side"
        );
        let side = if matches!(self.view, Some(View::Left)) {
            -1.
        } else {
            1.
        };
        let order = if solid {
            order(&items, side)?
        } else {
            (0..items.len()).collect()
        };
        let low: V = std::array::from_fn(|k| {
            items
                .iter()
                .map(|a| a.point(0)[k])
                .fold(f64::INFINITY, f64::min)
        });
        let high: V = std::array::from_fn(|k| {
            items
                .iter()
                .map(|a| a.point(7)[k])
                .fold(f64::NEG_INFINITY, f64::max)
        });
        let camera = Camera {
            origin: std::array::from_fn(|k| (low[k] + high[k]) / 2.),
            distance: if solid {
                (0..3).map(|k| high[k] - low[k]).fold(0., f64::max) * 3.
            } else {
                0.
            },
            side,
        };
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        let geometry: Vec<_> = items.iter().map(|a| a.samples(&camera)).collect();
        for vertices in &geometry {
            for &point in vertices {
                let p = camera.project(point);
                for k in 0..2 {
                    min[k] = min[k].min(p[k]);
                    max[k] = max[k].max(p[k]);
                }
            }
        }
        let scale = ((w - 2. * pad) / (max[0] - min[0])).min((h - 2. * pad) / (max[1] - min[1]));
        let pixel = |p: V| -> XY {
            let q = camera.project(p);
            std::array::from_fn(|k| [w, h][k] / 2. + (q[k] - (min[k] + max[k]) / 2.) * scale)
        };
        let mut commands = Vec::new();
        let mut report = Vec::new();
        let mut warnings = Vec::new();
        let pen = Pen {
            color: self.ink_color.clone().unwrap_or_else(|| "#243044".into()),
            width: self
                .line_width
                .unwrap_or((w.min(h) as f32 / 200.).clamp(1.5, 8.)),
            style: self.style,
        };
        ensure!(
            (0.5..=32.).contains(&pen.width),
            "line_width must be 0.5 to 32 pixels"
        );
        ensure!(
            pen.color.len() == 7
                && pen.color.starts_with('#')
                && pen.color[1..].bytes().all(|b| b.is_ascii_hexdigit()),
            "ink_color must be #RRGGBB"
        );
        let projected: Vec<Vec<XY>> = order
            .iter()
            .map(|&i| geometry[i].iter().copied().map(pixel).collect())
            .collect();
        let outlines: Vec<_> = if self.style != Style::Fill && !self.preview_only {
            order
                .iter()
                .zip(&projected)
                .map(|(&i, p)| Pen::outline(items[i].shape, p))
                .collect()
        } else {
            Vec::new()
        };
        for (index, &i) in order.iter().enumerate() {
            let a = &items[i];
            let corners = &projected[index];
            let [x, y]: XY =
                std::array::from_fn(|k| corners.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min));
            let [right, bottom]: XY = std::array::from_fn(|k| {
                corners
                    .iter()
                    .map(|p| p[k])
                    .fold(f64::NEG_INFINITY, f64::max)
            });
            let [cx, cy] = pixel(a.center);
            let width = (right - x) as f32;
            let height = (bottom - y) as f32;
            if width < 1. || height < 1. {
                warnings.push(format!(
                    "{} is smaller than one pixel; increase its size",
                    a.id
                ));
            }
            if !self.preview_only {
                if self.style != Style::Fill {
                    pen.draw(a.shape, corners, side, &outlines[index..], &mut commands);
                } else {
                    let fill = Some(shade(a.color, 1.));
                    match a.shape {
                        Shape::Triangle => commands.push(DrawCommand::FillPath {
                            vertices: corners
                                .iter()
                                .map(|&[x, y]| Point::new(x as f32, y as f32, 1.))
                                .collect(),
                            color: shade(a.color, 1.),
                            opacity: 1.,
                        }),
                        Shape::Rect => commands.push(DrawCommand::Rect {
                            x: x as f32,
                            y: y as f32,
                            width,
                            height,
                            radius: 0.,
                            fill,
                            stroke: None,
                            stroke_width: 1.,
                            opacity: 1.,
                        }),
                        Shape::Ellipse => commands.push(DrawCommand::Ellipse {
                            cx: cx as f32,
                            cy: cy as f32,
                            rx: width / 2.,
                            ry: height / 2.,
                            fill,
                            stroke: None,
                            stroke_width: 1.,
                            opacity: 1.,
                        }),
                        Shape::Sphere | Shape::Cylinder | Shape::Cone => {
                            a.paint_round(corners, &mut commands);
                        }
                        Shape::Box => {
                            let lateral = if side > 0. {
                                [1, 3, 7, 5]
                            } else {
                                [0, 2, 6, 4]
                            };
                            for (indices, tone) in
                                [(lateral, 0.68), ([4, 5, 7, 6], 1.), ([2, 3, 7, 6], 1.2)]
                            {
                                let vertices = indices
                                    .into_iter()
                                    .map(|n| {
                                        let [x, y] = corners[n];
                                        Point::new(x as f32, y as f32, 1.)
                                    })
                                    .collect();
                                commands.push(DrawCommand::FillPath {
                                    vertices,
                                    color: shade(a.color, tone),
                                    opacity: 1.,
                                });
                            }
                        }
                    }
                }
            }
            let round = |v: f64| (v * 100.).round() / 100.;
            let anchor = |sign: f64| {
                let mut p = a.center;
                p[1] += sign * a.size[1] / 2.;
                pixel(p).map(round)
            };
            report.push(json!({"id":a.id,"center":[round(cx),round(cy)],"top":anchor(1.),"bottom":anchor(-1.),
                "bounds":([x,y,right,bottom].map(round))}));
        }
        if !self.preview_only {
            canvas.apply_group(&commands)?;
        }
        Ok(
            json!({"composition_id":self.composition_id,"drawn":!self.preview_only,"revision":canvas.revision,
            "units":"px","objects":report,"warnings":warnings}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(objects: Value) -> SceneArgs {
        serde_json::from_value(json!({"composition_id":"demo","objects":objects})).unwrap()
    }

    #[test]
    fn defaults_fit_and_preview_is_read_only() {
        let mut canvas = Canvas::new(200, 100, 72, None).unwrap();
        let old = canvas.to_project_bytes().unwrap();
        let mut input = args(json!([{}, {}]));
        input.preview_only = true;
        let result = input.run(&mut canvas).unwrap();
        assert_eq!(
            result["objects"][0]["bounds"],
            json!([16.0, 8.0, 100.0, 92.0])
        );
        assert_eq!(result["objects"][1]["center"], json!([142.0, 50.0]));
        assert_eq!(canvas.to_project_bytes().unwrap(), old);
        input.preview_only = false;
        assert_eq!(
            input.run(&mut canvas).unwrap()["objects"],
            result["objects"]
        );
    }

    #[test]
    fn explicit_target_gap_and_offsets() {
        let input = args(json!([{"id":"base","width":4,"height":2},
            {"relation":"below"},{"target":"base","relation":"above","gap":0.5,"dx":-1},
            {"target":"base","relation":"left_of"},{"target":"base","relation":"center"}]));
        let result = resolve(&input.objects).unwrap();
        assert_eq!(result[1].center, [0., -1.5, 0.]);
        assert_eq!(result[2].center, [-1., 2., 0.]);
        assert_eq!(result[3].center, [-2.5, 0., 0.]);
        assert_eq!(result[4].center, [0., 0., 0.]);
    }

    #[test]
    fn stacked_boxes_share_projected_anchor_from_both_sides() {
        let mut canvas = Canvas::new(240, 150, 72, None).unwrap();
        let mut input =
            args(json!([{"shape":"长方体","width":4,"height":1,"depth":2},{"relation":"上方"}]));
        for view in [View::Left, View::Right] {
            input.view = Some(view);
            let result = input.run(&mut canvas).unwrap();
            let objs = &result["objects"];
            assert_eq!(objs[0]["top"], objs[1]["bottom"]);
            assert!(
                objs[1]["center"][1].as_f64().unwrap() < objs[0]["center"][1].as_f64().unwrap()
            );
            for obj in objs.as_array().unwrap() {
                let b = &obj["bounds"];
                assert!(b[0].as_f64().unwrap() >= 12. && b[1].as_f64().unwrap() >= 12.);
                assert!(b[2].as_f64().unwrap() <= 228. && b[3].as_f64().unwrap() <= 138.);
            }
        }
    }

    #[test]
    fn depth_order_and_group_undo_survive_replay() {
        let mut canvas = Canvas::new(180, 120, 72, None).unwrap();
        let blank = canvas.render();
        args(json!([{"shape":"ellipse"}])).run(&mut canvas).unwrap();
        let base = canvas.render();
        let result = args(json!([{"shape":"box"},{"relation":"behind"}]))
            .run(&mut canvas)
            .unwrap();
        assert_eq!(result["objects"][0]["id"], "item2");
        let picture = canvas.render();
        assert_ne!(base, picture);
        assert_eq!(
            Canvas::from_project_bytes(&canvas.to_project_bytes().unwrap())
                .unwrap()
                .render(),
            picture
        );
        canvas.undo(1).unwrap();
        assert_eq!(canvas.render(), base);
        canvas.undo(1).unwrap();
        assert_eq!(canvas.render(), blank);
        canvas.redo(2).unwrap();
        assert_eq!(canvas.render(), picture);
    }

    #[test]
    fn curved_shapes_share_anchors_and_replay_as_one_step() {
        for view in [View::Left, View::Right] {
            let mut canvas = Canvas::new(300, 360, 72, None).unwrap();
            let blank = canvas.render();
            let mut input = args(json!([
                {"shape":"box","width":4,"height":0.3},
                {"shape":"圆柱","width":2,"height":1,"relation":"上方"},
                {"shape":"球","relation":"above"},
                {"shape":"圆锥","relation":"above"}
            ]));
            input.view = Some(view);
            input.preview_only = true;
            let preview = input.run(&mut canvas).unwrap();
            assert_eq!(canvas.render(), blank);
            input.preview_only = false;
            let result = input.run(&mut canvas).unwrap();
            assert_eq!(preview["objects"], result["objects"]);
            for pair in result["objects"].as_array().unwrap().windows(2) {
                assert_eq!(pair[0]["top"], pair[1]["bottom"]);
            }
            let rendered = canvas.render();
            assert_ne!(rendered, blank);
            canvas.undo(1).unwrap();
            assert_eq!(canvas.render(), blank);
            canvas.redo(1).unwrap();
            assert_eq!(canvas.render(), rendered);
        }
    }

    #[test]
    fn sphere_fits_the_silhouette_and_center_of_every_solid_is_painted() {
        for shape in ["sphere", "cone", "cylinder"] {
            let mut canvas = Canvas::new(200, 200, 72, None).unwrap();
            let data = args(json!([{"shape":shape}])).run(&mut canvas).unwrap();
            let obj = &data["objects"][0];
            if shape == "sphere" {
                for (actual, expected) in obj["bounds"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .zip([16., 16., 184., 184.])
                {
                    assert!((actual.as_f64().unwrap() - expected).abs() < 0.1);
                }
            }
            let x = obj["center"][0].as_f64().unwrap() as usize;
            let y = obj["center"][1].as_f64().unwrap() as usize;
            let pixels = canvas.render();
            assert_eq!(pixels[(y * 200 + x) * 4 + 3], 255, "{shape}");
            assert_eq!(pixels[3], 0);
        }
    }

    #[test]
    fn ink_clips_hidden_lines_without_painting_over_the_paper() {
        let mut canvas = Canvas::new(200, 200, 72, None).unwrap();
        let mut input =
            args(json!([{"width":4,"height":1},{"shape":"ellipse","relation":"center","width":2}]));
        input.style = Style::Ink;
        input.line_width = Some(3.);
        input.ink_color = Some("#CD1223".into());
        input.run(&mut canvas).unwrap();
        let pixels = canvas.render();
        let pixel = |x: usize, y: usize| &pixels[(y * 200 + x) * 4..(y * 200 + x + 1) * 4];
        assert_eq!(pixel(100, 100)[3], 0);
        assert_eq!(pixel(100, 79)[3], 0);
        assert_eq!(pixel(30, 79), [205, 18, 35, 255]);
        assert_eq!(pixel(100, 58)[3], 255);
    }

    #[test]
    fn styles_preserve_layout_and_replay() {
        for objects in [
            json!([{"shape":"triangle"},{"shape":"rect","relation":"below"}]),
            json!([{"shape":"box"},{"shape":"sphere"},{"shape":"cone"},{"shape":"cylinder"}]),
        ] {
            let mut canvas = Canvas::new(320, 160, 72, None).unwrap();
            let blank = canvas.render();
            let mut input = args(objects);
            let mut last = None;
            let mut counts = vec![];
            for style in [Style::Ink, Style::Hatch, Style::Fill] {
                input.style = style;
                let result = input.run(&mut canvas).unwrap();
                if let Some(previous) = last {
                    assert_eq!(result["objects"], previous);
                }
                last = Some(result["objects"].clone());
                let rendered = canvas.render();
                counts.push(rendered.chunks_exact(4).filter(|p| p[3] > 0).count());
                canvas.undo(1).unwrap();
                assert_eq!(canvas.render(), blank);
                canvas.redo(1).unwrap();
                assert_eq!(canvas.render(), rendered);
                canvas.undo(1).unwrap();
            }
            assert!(
                counts[0] > 0 && counts[0] < counts[1] && counts[1] < counts[2],
                "{counts:?}"
            );
        }
    }

    #[test]
    fn invalid_input_is_actionable_and_atomic() {
        let mut canvas = Canvas::new(100, 100, 72, None).unwrap();
        let old = canvas.to_project_bytes().unwrap();
        for (objects, message) in [
            (json!([]), "1 to 128"),
            (json!([{"width":0}]), "dimensions"),
            (json!([{"id":"a"},{"id":"a"}]), "unique"),
            (json!([{},{"target":"missing"}]), "missing"),
            (json!([{"target":"item2"},{}]), "cyclic"),
            (json!([{},{"shape":"box"}]), "3D shapes"),
            (json!([{"shape":"box"},{"relation":"center"}]), "intersect"),
            (json!([{"color":"#错错"}]), "#336699"),
            (json!([{},{"relation":"behind"}]), "require 3D shapes"),
        ] {
            let error = args(objects).run(&mut canvas).unwrap_err().to_string();
            assert!(error.contains(message), "{error}");
            assert_eq!(canvas.to_project_bytes().unwrap(), old);
        }
    }
}
