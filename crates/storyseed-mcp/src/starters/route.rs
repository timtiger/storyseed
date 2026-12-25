//! A single ordered route. Stop positions stay fixed while labels move.
use super::{layout, responsive::Placement, Overrides, Page, Slots, Step, Tool};
use anyhow::{ensure, Context, Result};
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Value};
use storyseed_core::Canvas;

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(untagged)]
pub(super) enum Waypoint {
    Name(String),
    Stop(String, f64, f64),
    Bend(f64, f64),
}

pub(super) fn read_route<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<Vec<Waypoint>>, D::Error> {
    Vec::deserialize(d).map(Some)
}

#[derive(Deserialize)]
struct Sample {
    route: Vec<Waypoint>,
    background: Vec<Step>,
    bridge: Vec<Value>,
    trees: Vec<Point>,
    tree: Vec<Value>,
}

type Point = [f64; 2];
const TOP: f64 = 105.;
const FOOT: f64 = 80.;
const PAPER: &str = "#FFFCED";
const INK: &str = "#122D39";
const ROUTE: &str = "#DF502B";

struct Frame {
    w: f64,
    h: f64,
}

impl Frame {
    fn plot(&self) -> Rect {
        // Keep one line of text outside even the top and bottom corner stops.
        let pad = (self.h * 0.14).max(76.);
        Rect {
            x: self.w * 0.06,
            y: TOP + pad,
            w: self.w * 0.88,
            h: self.h - 2. * pad,
        }
    }

    fn project(&self, x: f64, y: f64) -> Point {
        let plot = self.plot();
        [plot.x + plot.w * x / 100., plot.y + plot.h * y / 100.]
    }

    fn automatic(&self, i: usize, n: usize) -> Point {
        // On tall pages run down the first column, then up the second.
        let tall = self.h > self.w;
        let span = if tall { self.plot().h } else { self.plot().w };
        let lanes = if span / (n - 1) as f64 >= if tall { 78. } else { 142. } {
            1
        } else {
            2
        };
        let per = n.div_ceil(lanes);
        let lane = i / per;
        let along = if lane == 0 { i } else { 2 * per - i - 1 };
        let a = 8. + 84. * along as f64 / (per - 1) as f64;
        let b = if lanes == 1 {
            50.
        } else {
            18. + 64. * lane as f64
        };
        if tall {
            self.project(b, a)
        } else {
            self.project(a, b)
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}
impl Rect {
    fn grow(self, d: f64) -> Self {
        Self {
            x: self.x - d,
            y: self.y - d,
            w: self.w + 2. * d,
            h: self.h + 2. * d,
        }
    }
    fn overlaps(self, b: Self) -> bool {
        self.x < b.x + b.w && b.x < self.x + self.w && self.y < b.y + b.h && b.y < self.y + self.h
    }
    // Clip the segment's parameter interval against both axes.
    fn crosses(self, a: Point, b: Point) -> bool {
        let (mut lo, mut hi) = (0_f64, 1_f64);
        for (p, q, min, max) in [
            (a[0], b[0], self.x, self.x + self.w),
            (a[1], b[1], self.y, self.y + self.h),
        ] {
            if p == q {
                if p < min || p > max {
                    return false;
                }
            } else {
                let u = (min - p) / (q - p);
                let v = (max - p) / (q - p);
                lo = lo.max(u.min(v));
                hi = hi.min(u.max(v));
            }
        }
        lo <= hi
    }
}

struct Route<'a> {
    path: Vec<Point>,
    stops: Vec<(usize, &'a str)>,
}

impl<'a> Route<'a> {
    fn new(frame: &Frame, items: &'a [Waypoint]) -> Result<Self> {
        use Waypoint::*;
        ensure!(
            (2..=32).contains(&items.len()),
            "starter_route requires 2-32 points including bends"
        );
        let auto = matches!(items[0], Name(_));
        let mut path = Vec::new();
        let mut stops = Vec::new();
        for (i, item) in items.iter().enumerate() {
            ensure!(
                matches!(item, Name(_)) == auto,
                "use either names only or positioned stops and bends"
            );
            if let Name(name) | Stop(name, ..) = item {
                ensure!(
                    !name.trim().is_empty()
                        && name.len() <= 256
                        && !name.chars().any(char::is_control),
                    "point {} needs a non-empty single-line name up to 256 bytes",
                    i + 1
                );
                stops.push((i, name.as_str()));
            }
            let point = match item {
                Name(_) => frame.automatic(i, items.len()),
                Stop(_, x, y) | Bend(x, y) => {
                    ensure!(
                        (0.0..=100.).contains(x) && (0.0..=100.).contains(y),
                        "point {} needs x and y between 0 and 100",
                        i + 1
                    );
                    frame.project(*x, *y)
                }
            };
            ensure!(
                path.last() != Some(&point),
                "remove repeated route point {}",
                i + 1
            );
            path.push(point);
        }
        ensure!(
            (2..=10).contains(&stops.len()),
            "starter_route requires 2-10 named stops"
        );
        ensure!(
            stops[0].0 == 0 && stops.last().unwrap().0 == path.len() - 1,
            "route must begin and end with named stops"
        );
        for (j, &(idx, _)) in stops.iter().enumerate() {
            let [x, y] = path[idx];
            for &(other, _) in &stops[..j] {
                let [u, v] = path[other];
                ensure!(
                    (x - u).hypot(y - v) >= 49.,
                    "stop {} overlaps another marker. Spread the stops apart",
                    j + 1
                );
            }
            let marker = Rect { x, y, w: 0., h: 0. }.grow(22.);
            for (k, pair) in path.windows(2).enumerate() {
                ensure!(
                    k == idx || k + 1 == idx || !marker.crosses(pair[0], pair[1]),
                    "another route segment covers stop {}. Move the bend or stop",
                    j + 1
                );
            }
        }
        Ok(Self { path, stops })
    }

    fn options(&self, frame: &Frame, idx: usize, width: f64, height: f64) -> Vec<Rect> {
        let [x, y] = self.path[idx];
        let (l, r, t, b) = (x - 30. - width, x + 30., y - 30. - height, y + 30.);
        let cx = x - width / 2.;
        let cy = y - height / 2.;
        let centered = cx.clamp(10., frame.w - width - 10.);
        [
            (centered, t),
            (centered, b),
            (r, cy),
            (l, cy),
            (x + 19., t),
            (x - 19. - width, t),
            (x + 19., b),
            (x - 19. - width, b),
        ]
        .into_iter()
        .map(|(x, y)| Rect {
            x,
            y,
            w: width,
            h: height,
        })
        .filter(|area| {
            if area.x < 9.
                || area.y < TOP + 5.
                || area.x + width > frame.w - 9.
                || area.y + height > TOP + frame.h - 5.
            {
                return false;
            }
            if self.stops.iter().any(|&(i, _)| {
                let [x, y] = self.path[i];
                area.overlaps(Rect { x, y, w: 0., h: 0. }.grow(26.))
            }) {
                return false;
            }
            !self
                .path
                .windows(2)
                .any(|p| area.grow(10.).crosses(p[0], p[1]))
        })
        .collect()
    }

    fn labels(&self, frame: &Frame) -> Result<Vec<Label<'a>>> {
        for size in [22., 19., 16., 14.] {
            let mut choices = Vec::new();
            let measure = |s: &str| Canvas::measure_text_width_str(s, size, true);
            for &(i, name) in &self.stops {
                let mut options = Vec::new();
                let mut add = |lines: Vec<&'a str>| {
                    let w = lines.iter().map(|s| measure(s)).fold(0., f32::max) as f64 + 24.;
                    if w > frame.w - 24. {
                        return;
                    }
                    let h = 12. + size as f64 * 1.25 * lines.len() as f64;
                    for area in self.options(frame, i, w, h) {
                        options.push(Label {
                            lines: lines.clone(),
                            area,
                            size: size as f64,
                        });
                    }
                };
                add(vec![name]);
                if name.chars().count() > 3 {
                    if let Some((a, b)) = layout::split_balanced(name, frame.w as f32, measure) {
                        add(vec![a, b]);
                    }
                }
                choices.push(options);
            }
            let mut order: Vec<_> = (0..choices.len()).collect();
            order.sort_by_key(|&i| choices[i].len());
            let mut selected = vec![None; choices.len()];
            let mut budget = 6000;
            if assign(&order, &choices, &mut selected, &mut budget) {
                return Ok(selected.into_iter().flatten().collect());
            }
        }
        anyhow::bail!(
            "map labels cannot fit. Shorten names, spread stops apart or change the aspect ratio"
        )
    }
}

#[derive(Clone)]
struct Label<'a> {
    lines: Vec<&'a str>,
    area: Rect,
    size: f64,
}

// Most constrained labels go first. Bound backtracking for adversarial dense inputs.
fn assign<'a>(
    order: &[usize],
    choices: &[Vec<Label<'a>>],
    selected: &mut [Option<Label<'a>>],
    budget: &mut usize,
) -> bool {
    let Some((&i, rest)) = order.split_first() else {
        return true;
    };
    for label in &choices[i] {
        if *budget == 0 {
            return false;
        }
        *budget -= 1;
        if selected
            .iter()
            .flatten()
            .any(|other| other.area.grow(5.).overlaps(label.area))
        {
            continue;
        }
        selected[i] = Some(label.clone());
        if assign(rest, choices, selected, budget) {
            return true;
        }
        selected[i] = None;
    }
    false
}

// Stretch the illustrated park only for the bundled example. Its original
// plotting area starts at y=105 and is 960 x 455, excluding the page furniture.
fn park(base: &mut Sample, frame: &Frame) -> Result<()> {
    let (sx, sy) = (frame.w / 960., frame.h / 455.);
    let mut foreground = Vec::new();
    for &[x, y] in &base.trees {
        let pin = Placement::pin((0., 0.), (x * sx, TOP + (y - TOP) * sy), sx.min(sy));
        for mut cmd in base.tree.clone() {
            pin.apply(&mut cmd)?;
            foreground.push(cmd);
        }
    }
    for mut cmd in base.bridge.clone() {
        // Extend the deck over the river, keeping both railings beside the route.
        let x = cmd["x"].as_f64().context("bridge x")?;
        let y = cmd["y"].as_f64().context("bridge y")?;
        cmd["x"] = json!(x * sx);
        cmd["y"] = json!(TOP + (336. - TOP) * sy + (y - 336.));
        cmd["width"] = json!(cmd["width"].as_f64().context("bridge span")? * sx);
        foreground.push(cmd);
    }
    for step in &mut base.background {
        for cmd in step
            .arguments
            .get_mut("commands")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            for key in ["x", "cx", "width", "rx"] {
                if let Some(n) = cmd[key].as_f64() {
                    cmd[key] = json!(n * sx);
                }
            }
            for key in ["y", "cy", "height", "ry"] {
                if let Some(n) = cmd[key].as_f64() {
                    cmd[key] = json!(if key == "cy" || key == "y" {
                        (n - TOP) * sy + TOP
                    } else {
                        n * sy
                    });
                }
            }
        }
        for stroke in step
            .arguments
            .get_mut("strokes")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            for point in stroke["points"].as_array_mut().context("park path")? {
                point[0] = json!(point[0].as_f64().context("park x")? * sx);
                point[1] = json!((point[1].as_f64().context("park y")? - TOP) * sy + TOP);
            }
        }
    }
    base.background.push(Step {
        tool: Tool::Draw,
        arguments: json!({"commands":foreground}),
    });
    Ok(())
}

fn paper(frame: &Frame) -> Vec<Step> {
    let mut strokes = Vec::new();
    for (side, slot, color) in [(false, "park", "#C6DFAA"), (true, "water", "#7BC7DA")] {
        for i in 0..10 {
            let offset = i as f64 * 14.;
            let points = [
                [0., 255.],
                [54., 225.],
                [99., 147.],
                [175., 122.],
                [245., 91.],
                [295., 0.],
            ]
            .map(|[x, y]| {
                let x = x * (1. + offset / 220.);
                let y = y * (1. + offset / 240.);
                if side {
                    [frame.w - x, TOP + frame.h - y]
                } else {
                    [x, TOP + y]
                }
            });
            strokes.push(json!({"brush":"pen","color":color,"color_slot":slot,"width":1.7,"curve":"natural","points":points}));
        }
    }
    vec![Step {
        tool: Tool::DrawCurves,
        arguments: json!({"units":"px","antialias":true,"strokes":strokes}),
    }]
}

fn draw(frame: &Frame, route: &Route, labels: &[Label], sample: bool, edits: &Overrides) -> Step {
    let mut out = Vec::new();
    let w = frame.w;
    let bottom = TOP + frame.h;
    let (title, subtitle) = if sample {
        ("松溪公园漫步", "P I N E    C R E E K     /     0 1")
    } else {
        ("路线示意图", "")
    };
    let wide = w >= 850.;
    let single = edits
        .starter_text
        .get("subtitle")
        .map_or(subtitle, String::as_str)
        .trim()
        .is_empty();
    out.push(
        json!({"type":"rect","x":0,"y":0,"width":w,"height":TOP,"fill":INK,"color_slot":"ink"}),
    );
    out.push(json!({"type":"text","x":34,"y":if wide || single {63}else{46},"text":title,"color":PAPER,
        "font_size":if wide {41}else{34},"align":"left","font_weight":"bold","slot":"title","slot_width":if wide && !single {w-455.}else{w-72.}}));
    out.push(json!({"type":"text","x":if wide {w-36.}else{35.},"y":if wide {58}else{81},"text":subtitle,"color":"#98D8BE",
        "font_size":16,"align":if wide {"right"}else{"left"},"font_weight":"bold","slot":"subtitle","slot_width":if wide {345.}else{w-72.}}));
    for (width, color) in [(19., PAPER), (10., ROUTE)] {
        for pair in route.path.windows(2) {
            let [x1, y1] = pair[0];
            let [x2, y2] = pair[1];
            let mut cmd =
                json!({"type":"line","x1":x1,"y1":y1,"x2":x2,"y2":y2,"width":width,"color":color});
            if color == ROUTE {
                cmd["color_slot"] = json!("route");
            }
            out.push(cmd);
        }
        for &[cx, cy] in &route.path[1..route.path.len() - 1] {
            let mut cmd =
                json!({"type":"ellipse","cx":cx,"cy":cy,"rx":width/2.,"ry":width/2.,"fill":color});
            if color == ROUTE {
                cmd["color_slot"] = json!("route");
            }
            out.push(cmd);
        }
    }
    for (i, (&(idx, _), label)) in route.stops.iter().zip(labels).enumerate() {
        let [x, y] = route.path[idx];
        let last = i + 1 == labels.len();
        out.push(json!({"type":"ellipse","cx":x,"cy":y,"rx":23,"ry":23,"fill":PAPER}));
        out.push(json!({"type":"ellipse","cx":x,"cy":y,"rx":19,"ry":19,
            "fill":if last {ROUTE}else{INK},"color_slot":if last {"route"}else{"ink"}}));
        out.push(json!({"type":"text","x":x,"y":y+7.,"text":(i+1).to_string(),"font_size":20,"font_weight":"bold","align":"center","color":PAPER}));
        let a = label.area;
        out.push(
            json!({"type":"rect","x":a.x,"y":a.y,"width":a.w,"height":a.h,"radius":9,"fill":PAPER}),
        );
        for (line, text) in label.lines.iter().enumerate() {
            out.push(json!({"type":"text","x":a.x+a.w/2.,"y":a.y+6.+label.size*(1.+1.25*line as f64),
                "text":text,"font_size":label.size,"font_weight":"bold","align":"center","color":INK,"color_slot":"ink"}));
        }
    }
    out.push(json!({"type":"rect","x":0,"y":bottom,"width":w,"height":FOOT,"fill":PAPER}));
    out.push(json!({"type":"line","x1":34,"x2":85,"y1":bottom+40.,"y2":bottom+40.,"color":ROUTE,"color_slot":"route","width":8}));
    out.push(json!({"type":"text","x":104,"y":bottom+47.,"text":format!("起点 01   →   终点 {:02}",labels.len()),
        "color":INK,"color_slot":"ink","font_weight":"bold","font_size":20}));
    out.push(json!({"type":"text","x":w-34.,"y":bottom+46.,"text":"路线示意  /  非等比例","color":INK,"color_slot":"ink","font_size":17,"align":"right"}));
    Step {
        tool: Tool::Draw,
        arguments: json!({"commands":out}),
    }
}

pub(super) fn recipe(page: &Page, id: &str, edits: &Overrides) -> Result<(Vec<Step>, Slots)> {
    let scale = page.width.min(page.height) as f64 / 640.;
    let frame = Frame {
        w: page.width as f64 / scale,
        h: page.height as f64 / scale - TOP - FOOT,
    };
    let sample = edits.starter_route.is_none();
    let (items, mut steps) = if let Some(items) = &edits.starter_route {
        (items.clone(), paper(&frame))
    } else {
        let mut base: Sample = serde_json::from_str(page.source)?;
        park(&mut base, &frame)?;
        (base.route, base.background)
    };
    let route = Route::new(&frame, &items)?;
    let labels = route.labels(&frame)?;
    steps.push(draw(&frame, &route, &labels, sample, edits));
    let mut slots = edits.apply(&mut steps, page)?;
    let placement = Placement::pin((0., 0.), (0., 0.), scale);
    for step in &mut steps {
        step.arguments["composition_id"] = json!(id);
        for cmd in step
            .arguments
            .get_mut("commands")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            placement.apply(cmd)?;
        }
        for stroke in step
            .arguments
            .get_mut("strokes")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            if let Some(width) = stroke["width"].as_f64() {
                stroke["width"] = json!(width * scale);
            }
            for point in stroke["points"].as_array_mut().context("map path")? {
                for v in point.as_array_mut().context("map point")? {
                    *v = json!(v.as_f64().context("map coordinate")? * scale);
                }
            }
        }
    }
    let p = frame.plot();
    slots.map = Some(
        json!({"sample":sample,"automatic":matches!(items[0],Waypoint::Name(_)),
        "stops":labels.len(),"plot_px":[p.x*scale,p.y*scale,p.w*scale,p.h*scale]}),
    );
    slots.starter_route = Some(items);
    Ok((steps, slots))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::starters::{HelpArgs, Starter};

    #[test]
    fn malformed_routes_never_select_the_sample() {
        for route in [
            json!(null),
            json!([1, 2]),
            json!([["A", 0, "0"], ["B", 90, 90]]),
            json!([["A", 0, 0, 0], ["B", 90, 90]]),
        ] {
            assert!(serde_json::from_value::<HelpArgs>(
                json!({"starter":"map","starter_route":route})
            )
            .is_err());
        }
        for args in [
            json!({"starter":"chart","starter_route":["A","B"]}),
            json!({"starter":"map","starter_steps":["A","B"]}),
            json!({"starter":"map","starter_data":[["A",1]]}),
            json!({"starter":"map","starter_route":[["A",-0.01,5],["B",100,100]]}),
            json!({"starter":"map","starter_route":[[4,5],["A",25,30],["B",100,100]]}),
            json!({"starter":"map","starter_route":[["A",0,0],[0,0],["B",100,100]]}),
            json!({"starter":"map","starter_route":vec!["A";33]}),
        ] {
            let args: HelpArgs = serde_json::from_value(args).unwrap();
            assert!(args.recipe(args.starter.unwrap()).is_err());
        }
    }

    #[test]
    fn segment_test_checks_the_line_not_just_its_bounds() {
        let r = Rect {
            x: 1.,
            y: 3.,
            w: 1.,
            h: 1.,
        };
        assert!(!r.crosses([0., 0.], [5., 5.]));
        assert!(r.crosses([5., 0.], [0., 5.]));
        assert!(r.crosses([1., 0.], [1., 3.]));
        assert!(r.crosses([0., 4.], [5., 4.]));
        assert!(!r.crosses([1., 2.], [5., 2.]));
    }

    #[test]
    fn corner_stops_keep_their_positions_and_bends_have_no_labels() -> Result<()> {
        use Waypoint::*;
        let items = [
            Stop("North entrance".into(), 0., 0.),
            Bend(60., 25.),
            Stop("South gate".into(), 100., 100.),
        ];
        let frame = Frame { w: 640., h: 455. };
        let route = Route::new(&frame, &items)?;
        assert_eq!(
            route.path,
            vec![
                frame.project(0., 0.),
                frame.project(60., 25.),
                frame.project(100., 100.)
            ]
        );
        let labels = route.labels(&frame)?;
        assert_eq!(labels.len(), 2);
        for label in labels {
            let area = label.area;
            assert!(
                area.x > 0.
                    && area.x + area.w < frame.w
                    && area.y > TOP
                    && area.y + area.h < TOP + frame.h
            );
        }
        Ok(())
    }

    #[test]
    fn label_search_can_reassign_a_previous_choice() {
        let choice = |x| Label {
            lines: vec!["name"],
            area: Rect {
                x,
                y: 0.,
                w: 10.,
                h: 10.,
            },
            size: 14.,
        };
        let options = vec![vec![choice(0.), choice(50.)], vec![choice(2.), choice(3.)]];
        let mut selected = vec![None; 2];
        assert!(assign(&[0, 1], &options, &mut selected, &mut 50));
        assert_eq!(selected[0].as_ref().unwrap().area.x, 50.);
    }
}
