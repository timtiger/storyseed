//! Dry graphite. Nearby contacts share a footprint. When buildup is enabled,
//! visits separated by a longer trip along the path also deposit material.
use super::GraphiteTexture;
use super::{
    alpha_blend_pixel, lerp, paper::noise, parse_hex_rgb, BlendMode, Canvas, DrawCommand, Point,
};
use anyhow::{ensure, Result};

mod smudge;
mod lift;

pub(super) fn handles(cmd: &DrawCommand) -> bool {
    matches!(cmd, DrawCommand::Graphite { .. } | DrawCommand::GraphiteSmudge { .. }
        | DrawCommand::GraphiteLift { .. })
}

#[derive(Debug, Clone)]
pub(super) struct Bed {
    deposits: Vec<Deposit>,
    ground: lift::Ground,
}

#[derive(Default, Clone, Copy)]
struct Contact {
    load: f32,
    across: f32,
    along: f32,
    edge: f32,
}

struct Lead {
    radius: f32,
    softness: f32,
    side: bool,
    refined: bool,
    lift_start: f32,
    lift_end: f32,
    grain: f32,
    scale: f32,
    tooth: Option<f32>,
    flat: bool,
    imprint: bool,
    fine: bool,
    feather: [f32; 2],
    texture: GraphiteTexture,
    bundle_weight: f32,
    settling: f32,
}

// A small, replayable approximation of the paper surface. Loose graphite
// can be pressed into the tooth. Compressed paper catches less new lead.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Deposit {
    loose: u8,
    pressed: u8,
}

impl Deposit {
    fn mark(
        &mut self,
        value: f32,
        opacity: f32,
        lead: &Lead,
        tooth: f32,
        pixel: (usize, usize),
    ) -> f32 {
        let softness = lead.softness;
        let loose = self.loose as f32 / 255.;
        let pressed = self.pressed as f32 / 255.;
        let soft = softness.clamp(0., 1.);
        let hard = (1. - softness * 2.).clamp(0., 1.);
        // Paper yields under the tip even where little graphite adheres.
        // Keep this texture fixed on the sheet and independent of the
        // pigment grain, which already modulates the incoming value.
        let (pigment, load) = if lead.imprint {
            let x = (pixel.0 as f32 + 0.5) / lead.scale;
            let y = (pixel.1 as f32 + 0.5) / lead.scale;
            let spring = noise((x + 0.21 * y) / 14., y / 11.);
            let fibres = noise(x / 10., (0.35 * x + y) / 16.);
            let tint_scale = (1. + 0.6 * softness) * (1. + 0.76 * lead.grain * fibres);
            let load = 1. + lead.grain * (0.61 * spring + 0.12 * fibres);
            ((value * tint_scale).min(1.), load)
        } else {
            (value, 1.)
        };
        let pickup = pigment * (1. - pressed * soft * (1. - 0.4 * tooth));
        // Compaction consumes part of the loose layer, so repeated hard
        // strokes can't keep reusing the same pool indefinitely.
        let force = value * hard;
        let spread = 1. - (-force * loose * (8. + 10. * tooth)).exp();
        let alpha = opacity * overlay(pickup, spread);
        let remaining = loose * (1. - opacity * force);
        self.loose = (255. * overlay(remaining, opacity * pickup * soft)).round() as u8;
        // Hard leads can dent a sheet while leaving a very faint mark.
        // Divide out the lead's tint before estimating mechanical pressure.
        let compression = 1. - (-force * load / tint(softness)).exp();
        self.pressed = (255. * overlay(pressed, opacity * compression)).round() as u8;
        alpha
    }
}

// Track the smooth reference and mechanical load only during a sweep. The
// persistent paper still needs just the two original deposit bytes per pixel.
#[derive(Clone, Copy, Default)]
struct Coat {
    pigment: f32,
    smooth: f32,
    work: f32,
}

impl Coat {
    fn add(&mut self, lead: &Lead, c: Contact, x: usize, y: usize, gain: f32) {
        self.pigment = overlay(self.pigment, gain * lead.value(c, x, y));
        if lead.settling > 0. {
            self.smooth = overlay(self.smooth, gain * lead.tone(c));
            // Light contacts ride over hollows. Weight the loaded centre
            // more heavily than the barely touching sides of the lead.
            self.work += gain * (c.load - 0.16).max(0.).powi(2);
        }
    }

    fn settled(self, lead: &Lead, bed: Deposit) -> f32 {
        if self.work == 0. || self.smooth == self.pigment {
            return self.pigment;
        }
        let loose = bed.loose as f32 / 255.;
        let work = self.work * (1. + 6. * loose);
        let amount = lead.settling * work / (0.38 + work);
        lerp(self.pigment, self.smooth, amount)
    }
}

// Only allocated for buildup. Keep the first visit separate so that
// traversing the seam of a closed curve doesn't leave a dark spot.
#[derive(Clone, Copy, Default)]
struct Visits {
    first: Contact,
    start: f32,
    last: f32,
    tangent: [f32; 2],
    first_tangent: [f32; 2],
    deposited: Coat,
    gain: f32,
}

fn overlay(base: f32, amount: f32) -> f32 {
    base + (1. - base) * amount
}

impl Visits {
    // Adjacent parts of a right-angle turn may project onto one pixel
    // up to a diameter apart. Ease in over the following radius so the
    // turnaround leaves no hard band across a wide stroke.
    fn gain(gap: f32, radius: f32) -> f32 {
        super::paper::ease((gap / radius - 2.).clamp(0., 1.))
    }

    // A broad face is short along the direction of travel. When it doubles
    // back the tip clears a pixel sooner than at a right-angle corner.
    fn clearance(&self, tangent: [f32; 2], lead: &Lead) -> f32 {
        if !lead.flat {
            return lead.radius;
        }
        let dot = self.tangent[0] * tangent[0] + self.tangent[1] * tangent[1];
        let reversal = super::paper::ease((-dot).clamp(0., 1.));
        lead.radius * (1. - 0.5 * reversal)
    }

    fn advance(
        &mut self,
        current: &mut Contact,
        along: f32,
        tangent: [f32; 2],
        lead: &Lead,
        pixel: (usize, usize),
    ) {
        let radius = self.clearance(tangent, lead);
        if current.load == 0. {
            self.start = along;
            self.first_tangent = tangent;
        } else if along - self.last > 2. * radius {
            if self.first.load == 0. {
                self.first = *current;
            } else {
                self.deposited
                    .add(lead, *current, pixel.0, pixel.1, self.gain);
            }
            self.gain = Self::gain(along - self.last, radius);
            *current = Contact::default();
        }
        self.last = along;
        self.tangent = tangent;
    }

    fn finish(
        &self,
        mut current: Contact,
        loop_length: f32,
        lead: &Lead,
        x: usize,
        y: usize,
    ) -> Coat {
        let mut value = self.deposited;
        if self.first.load == 0. {
            value.add(lead, current, x, y, 1.);
            return value;
        }
        let seam = Self::gain(
            loop_length - (self.last - self.start),
            self.clearance(self.first_tangent, lead),
        );
        let gain = self.gain.min(seam);
        let mut first = self.first;
        if gain < 1. && current.load > first.load {
            std::mem::swap(&mut current, &mut first);
        }
        value.add(lead, first, x, y, 1.);
        value.add(lead, current, x, y, gain);
        value
    }
}

struct Segment {
    a: Point,
    b: Point,
    prev: Option<Point>,
    next: Option<Point>,
    length: f32,
    offset: f32,
    reach: f32,
    caps: [f32; 2],
}

impl Segment {
    // At an internal joint, sweep rejects samples beyond the joint that
    // project into the neighbouring segment. Bound that same test per row
    // so a wide tip doesn't revisit a diameter of pixels at every sample.
    // The extra pixel keeps the original float comparisons at the boundary.
    fn clip_joint(
        joint: Point, other: Point, neighbor: Point, y: f32,
        span: &mut std::ops::Range<usize>,
    ) {
        let dx = other.x - joint.x;
        let nx = neighbor.x - joint.x;
        if dx * nx >= 0. {
            return;
        }
        let v = y - joint.y;
        let cut = joint.x - v * (other.y - joint.y) / dx;
        let adjacent = joint.x - v * (neighbor.y - joint.y) / nx;
        if dx > 0. {
            span.start = span.start.max((cut.min(adjacent) - 1.) as usize);
        } else {
            span.end = span.end.min((cut.max(adjacent) + 1.).ceil() as usize);
        }
    }

    // Near vertical, the row spans alone are wide. Bound the same two
    // projections over the full horizontal extent before visiting rows.
    fn clip_rows(
        joint: Point, other: Point, neighbor: Point, margin: f32,
        rows: &mut std::ops::Range<usize>,
    ) {
        let dy = other.y - joint.y;
        let ny = neighbor.y - joint.y;
        if dy * ny >= 0. {
            return;
        }
        let dx = (other.x - joint.x).abs();
        let slope = (dx / dy).abs().max(((neighbor.x - joint.x) / ny).abs());
        let extent = (margin + dx + 1.) * slope + 1.;
        if dy > 0. {
            rows.start = rows.start.max((joint.y - extent) as usize);
        } else {
            rows.end = rows.end.min((joint.y + extent).ceil() as usize);
        }
    }

    // A short transverse move between opposed strokes slides the same
    // face sideways. Its narrow axis remains aligned with the two passes.
    fn bridge_scale(&self, end: &Self, radius: f32) -> f32 {
        let (Some(p), Some(q)) = (self.prev, end.next) else {
            return 1.;
        };
        let (dx, dy) = (end.b.x - self.a.x, end.b.y - self.a.y);
        let length = dx.hypot(dy);
        if length >= 2. * radius || length == 0. {
            return 1.;
        }
        let (ax, ay) = (self.a.x - p.x, self.a.y - p.y);
        let (bx, by) = (q.x - end.b.x, q.y - end.b.y);
        let (a, b) = (ax.hypot(ay), bx.hypot(by));
        if a == 0. || b == 0. {
            return 1.;
        }
        let opposed = (-(ax * bx + ay * by) / (a * b)).clamp(0., 1.);
        let transverse =
            ((ax * dy - ay * dx).abs() / a + (bx * dy - by * dx).abs() / b) / (2. * length);
        let short = super::paper::ease((2. - length / radius).clamp(0., 1.));
        1. - 0.7 * short * opposed * transverse.clamp(0., 1.)
    }
}

// The MCP sampler can split a straight lateral move into many tiny
// segments. Compute its footprint once, retaining every pressure sample.
fn prepare_flat(path: &mut [Segment], radius: f32) {
    let mut start = 0;
    while start < path.len() {
        let first = &path[start];
        let (x, y) = (first.b.x - first.a.x, first.b.y - first.a.y);
        let mut end = start;
        while let Some(next) = path.get(end + 1) {
            let dot = x * (next.b.x - next.a.x) + y * (next.b.y - next.a.y);
            if dot < 0.999 * first.length * next.length {
                break;
            }
            end += 1;
        }
        let reach = first.bridge_scale(&path[end], radius);
        for segment in &mut path[start..=end] {
            segment.reach = reach;
        }
        if start > 0 {
            path[start - 1].caps[1] = reach;
        }
        if let Some(next) = path.get_mut(end + 1) {
            next.caps[0] = reach;
        }
        start = end + 1;
    }
    // A direct reversal has no lateral segment, including where an
    // out-and-back path closes. Keep the short cap at both ends.
    for s in path {
        for (i, (a, b, neighbor)) in [(s.a, s.b, s.prev), (s.b, s.a, s.next)]
            .into_iter()
            .enumerate()
        {
            if let Some(p) = neighbor {
                let (x, y) = (p.x - a.x, p.y - a.y);
                let len = x.hypot(y);
                if len > 0. {
                    let aligned = ((b.x - a.x) * x + (b.y - a.y) * y) / (s.length * len);
                    let reversal = super::paper::ease(((aligned - 0.9) * 10.).clamp(0., 1.));
                    s.caps[i] = s.caps[i].min(lerp(1., 1. / 3.2, reversal));
                }
            }
        }
    }
}

fn segments(path: &[Point]) -> Vec<Segment> {
    let n = path.len();
    let closed = n > 2 && path[0].x == path[n - 1].x && path[0].y == path[n - 1].y;
    let mut offset = 0.;
    let mut out = Vec::with_capacity(n);
    for (i, pair) in path.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let length = dx.hypot(dy);
        if length == 0. {
            continue;
        }
        if i == 0 {
            // Anchor straight lines to the page even when their start moves.
            offset = a.x * (dx / length) + a.y * (dy / length);
        }
        let prev = if i > 0 {
            Some(path[i - 1])
        } else {
            closed.then(|| path[n - 2])
        };
        let next = path.get(i + 2).copied().or_else(|| closed.then(|| path[1]));
        out.push(Segment {
            a,
            b,
            prev,
            next,
            length,
            offset,
            reach: 1.,
            caps: [1., 1.],
        });
        offset += length;
    }
    out
}

impl Lead {
    // In canvas coordinates positive transverse distance is to the right
    // of travel. Blend the two coverages around the actual end caps.
    fn edge_fade(&self, t: f32, across: f32, cap: bool, distance: f32) -> f32 {
        let fade = |amount: f32| {
            if amount > 0. {
                super::paper::ease(((1. - t) / amount).min(1.))
            } else {
                1.
            }
        };
        let [left, right] = self.feather;
        if left == right {
            return fade(left);
        }
        if cap && distance > 0. {
            let weight = super::paper::ease(0.5 + 0.5 * (across / distance).clamp(-1., 1.));
            return lerp(fade(left), fade(right), weight);
        }
        fade(if across < 0. { left } else { right })
    }

    fn tone(&self, c: Contact) -> f32 {
        let mut tone = c.load.sqrt() * tint(self.softness);
        if let Some(depth) = self.tooth {
            tone /= 0.47 + 0.96 * tint(self.softness);
            if self.flat {
                tone *= 1. - 0.13 * (0.75 - depth).max(0.);
            }
        }
        tone
    }

    fn fibres(&self, u: f32, v: f32, tooth: f32) -> (f32, f32) {
        if self.texture == GraphiteTexture::Standard {
            return (
                noise((u + 0.18 * v) / 2.9, v / 5.4),
                noise((u + v) / 4.7, v / 3.6),
            );
        }
        // Offset two differently oriented grain fields with a slowly
        // changing fibre direction. All coordinates remain on the sheet:
        // no dependence on travel direction, pressure, or tip width.
        let warp = noise(83. + u / 7.7, 41. + v / 8.3);
        let weight = self.bundle_weight;
        let bundles = if weight > 0. {
            // Long bundles carry relief through reduction. Shorter, crossing
            // fibres break their outlines without changing the paper depth.
            let twist = noise(63. + v / 6.4, 27. + u / 5.8);
            let x = u + 1.88 * warp;
            let y = v + 1.67 * twist;
            let bundle = noise(
                (1024. + 0.43 * x - 0.12 * y).abs(),
                103. + 0.09 * x + 0.18 * y,
            );
            let crossing = noise(
                522. + 0.39 * x + 0.15 * y,
                (1024. + 0.17 * x - 0.19 * y).abs(),
            );
            let pair = (1.31 * bundle - 0.36 * tooth, 1.32 * crossing);
            if weight >= 1. {
                return pair;
            }
            pair
        } else {
            (0., 0.)
        };
        let x = u + 0.84 * warp;
        let y = v - 0.63 * warp;
        // Rotated coordinates can cross zero on very tall pages.
        let fibre = noise(
            (1024. + 0.41 * x - 0.27 * y).abs(),
            201. + 0.19 * x + 0.30 * y,
        );
        let speck = noise(
            522. + 0.36 * x + 0.63 * y,
            (1024. + 0.56 * x - 0.31 * y).abs(),
        );
        let fine = (0.42 * fibre + 0.12 * tooth, 0.66 * speck);
        if weight == 0. {
            return fine;
        }
        (
            lerp(fine.0, bundles.0, weight),
            lerp(fine.1, bundles.1, weight),
        )
    }

    fn value(&self, c: Contact, x: usize, y: usize) -> f32 {
        transfer(
            c,
            x as f32 + 0.5,
            y as f32 + 0.5,
            self.scale,
            self.grain,
            self,
        )
    }

    fn contact_radius(&self, pressure: f32, along: f32) -> f32 {
        let fraction = if self.side {
            // A lightly held flat lead still covers the paper. Narrow it
            // only near an explicit lift, over approximately one diameter.
            let width = 0.74 + 0.26 * pressure;
            if self.refined {
                let distance = (along - self.lift_start).min(self.lift_end - along);
                let lift = (distance / (2. * self.radius)).clamp(0., 1.);
                width * (lift * (2. - lift)).sqrt()
            } else {
                width
            }
        } else if self.refined {
            let root = pressure.sqrt();
            root * (1.15 - 0.15 * root)
        } else {
            0.32 + 0.68 * pressure.sqrt()
        };
        self.radius * fraction
    }

    // Project each pixel onto the centerline. A flattened lead leaves a
    // broader, softer band with short caps and an uneven working edge.
    fn sweep(
        &self,
        segment: &Segment,
        top: usize,
        rows: &mut [Contact],
        columns: std::ops::Range<usize>,
        visits: &mut [Visits],
    ) {
        let width = columns.len();
        let Segment {
            a,
            b,
            prev,
            next,
            length: len,
            offset,
            reach,
            caps,
        } = *segment;
        let margin = self.radius + 0.5;
        let start = ((a.y.min(b.y) - margin) as usize).max(top);
        let end = ((a.y.max(b.y) + margin).ceil() as usize).min(top + rows.len() / width);
        if start >= end {
            return;
        }
        let left = columns.start.max((a.x.min(b.x) - margin) as usize);
        let right = columns.end.min((a.x.max(b.x) + margin).ceil() as usize);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let (tx, ty) = (dx / len, dy / len);
        // Both adjacent segments must assign the outer corner to the
        // same edge, even when the tangent turns through more than 90°.
        let turn_start = prev.map_or(0., |p| (a.x - p.x) * dy - (a.y - p.y) * dx);
        let turn_end = next.map_or(0., |p| dx * (p.y - b.y) - dy * (p.x - b.x));
        let clip = self.refined && margin >= 8.;
        let mut scan = start..end;
        if clip {
            if let Some(p) = prev {
                Segment::clip_rows(a, b, p, margin, &mut scan);
            }
            if let Some(p) = next {
                Segment::clip_rows(b, a, p, margin, &mut scan);
            }
        }
        for y in scan {
            let v = y as f32 + 0.5 - a.y;
            let base = (y - top) * width;
            let mut span = left..right;
            if clip {
                if let Some(p) = prev {
                    Segment::clip_joint(a, b, p, y as f32 + 0.5, &mut span);
                }
                if let Some(p) = next {
                    Segment::clip_joint(b, a, p, y as f32 + 0.5, &mut span);
                }
            }
            for x in span {
                let i = base + (x - columns.start);
                let u = x as f32 + 0.5 - a.x;
                let across = v * tx - u * ty;
                let along = u * tx + v * ty;
                let s = along.clamp(0., len);
                // Only the two true ends have a short flat cap. At a joint,
                // cover the outside sector swept by the rotating lead. Never
                // extend a high-pressure sample into the next segment.
                let neighbor = if self.refined && along < 0. {
                    prev.map(|p| (p, a))
                } else if self.refined && along > len {
                    next.map(|p| (p, b))
                } else {
                    None
                };
                if let Some((p, joint)) = neighbor {
                    let ex = x as f32 + 0.5 - joint.x;
                    let ey = y as f32 + 0.5 - joint.y;
                    if ex * (p.x - joint.x) + ey * (p.y - joint.y) > 0. {
                        continue;
                    }
                }
                let extra = (along - s)
                    * if self.side && neighbor.is_none() {
                        3.2
                    } else if self.flat {
                        1. / caps[usize::from(along > len)]
                    } else {
                        1.
                    };
                let d2 = across * across + extra * extra;
                if d2 >= margin * margin {
                    continue;
                }
                let pressure = lerp(a.pressure, b.pressure, s / len);
                let r = self.contact_radius(pressure, offset + s) * reach;
                let d = d2.sqrt();
                let across = if neighbor.is_some() {
                    d.copysign(across)
                } else {
                    across
                };
                let coverage = (r + 0.5 - d).clamp(0., (2. * r).min(1.));
                if coverage == 0. {
                    continue;
                }
                // A subpixel band between two rows should touch both.
                let t = (d / r.max(0.85)).min(1.);
                let profile = if self.side && self.refined {
                    let falloff = 1. - t * t;
                    falloff * (1. - 0.42 * t * t) * (0.74 - 0.2 * across / r.max(0.5))
                } else if self.side {
                    (1. - t * t) * (0.72 - 0.24 * across / r.max(0.5))
                } else {
                    1. - (0.36 + 0.3 * self.softness) * t * t
                };
                // Transfer uses a square-root pressure curve. Keep partial
                // pixel coverage linear, especially on hairline strokes.
                let mut load = coverage * coverage * profile * pressure;
                if self.feather != [0., 0.] && r > 1. {
                    // Preserve subpixel coverage on hairlines and tapered ends.
                    // Fade the load before buildup, imprint and deposit, using
                    // the same footprint as the selected tip. Tone uses sqrt.
                    let turn = if along < 0. { turn_start } else { turn_end };
                    let signed = if neighbor.is_some() && turn != 0. {
                        d.copysign(-turn)
                    } else {
                        across
                    };
                    let fade = self.edge_fade(t, signed, neighbor.is_none() && extra != 0., d);
                    let resolved = super::paper::ease((r - 1.).min(1.));
                    load *= lerp(1., fade, resolved).powi(2);
                }
                if load > 0. && !visits.is_empty() {
                    visits[i].advance(&mut rows[i], offset + s, [tx, ty], self, (x, y));
                }
                if load > rows[i].load {
                    rows[i] = Contact {
                        load,
                        across,
                        along: offset + s,
                        edge: t,
                    };
                }
            }
        }
    }
}

fn tint(softness: f32) -> f32 {
    0.27 + 0.69 * softness
}

// Paper peaks pick up graphite first. More pressure and softer grades
// reach the recesses. Fine striations follow the stroke, not the paper.
fn transfer(c: Contact, x: f32, y: f32, scale: f32, grain: f32, lead: &Lead) -> f32 {
    let softness = lead.softness;
    let tone = lead.tone(c);
    if grain == 0. {
        return tone;
    }
    let (u, v) = (x / scale, y / scale);
    let tooth = noise(u * 0.84, v * 1.03) * 0.56
        + noise((u + 0.35 * v) / 3.7, v / 1.6) * 0.3
        + noise(u / 6., v / 4.) * 0.14;
    let track = c.across / scale;
    if lead.refined {
        // Short broken lead tracks follow distance travelled, including
        // diagonal moves where x + y would otherwise be constant.
        let run = (8192. + c.along / scale / 21.).abs();
        let ridge = noise((8192. + track).abs(), run);
        let drag = noise((4096. + track / 3.6).abs(), run * 0.52);
        let relief = tooth * (0.67 + 0.64 * softness) * (1.59 - 1.52 * tone)
            + (ridge * 0.38 + drag * 0.19) * (1. - tone);
        let edge = c.edge * c.edge;
        let wear = edge * edge * (0.56 * ridge + 0.58 * tooth);
        if lead.fine {
            // Estimate the loaded width in paper coordinates. Reduce long
            // streaks and large valleys first, retaining the fine paper tooth.
            // The response multiplies the deposited tone, so a lift stays blank.
            let width = 2. * lead.radius * c.load.sqrt() / scale;
            let coarse = width / (width + 3.);
            let mut texture = tooth * (0.62 + 0.46 * softness) * (1.3 - tone)
                + (0.28 + 0.72 * coarse) * ((ridge * 0.38 + drag * 0.19) * (1. - tone) + wear);
            if let Some(depth) = lead.tooth {
                let (fibres, flakes) = lead.fibres(u, v, tooth);
                texture += (0.18 + 0.82 * coarse)
                    * depth
                    * (0.71 + 1.63 * softness.max(0.))
                    * (fibres + 0.67 * flakes);
            }
            // Soft saturation keeps a single grain from erasing the entire
            // contact or creating an isolated dark fleck.
            let amount = grain * texture;
            let limit = 0.62 + 0.33 * coarse;
            let pickup = 1. + amount / (1. + (amount / limit).powi(2)).sqrt();
            return (tone * pickup).min(1.);
        }
        if let Some(depth) = lead.tooth {
            // Valleys persist across visits and changes of direction. Keep
            // the longer fibres fixed to the sheet, independent of the lead.
            let (fibres, flakes) = lead.fibres(u, v, tooth);
            let grain_size = 0.71 + 1.63 * softness.max(0.);
            let relief =
                0.56 * relief + depth * grain_size * (fibres + 0.65 * tooth + 0.67 * flakes);
            // A trace of lead reaches the deeper hollows. A hard clip to
            // zero here would leave bright pinholes after repeated rubbing.
            // The broad face bridges small irregularities on smooth paper.
            let contrast = if lead.flat {
                1. + softness * (1.25 * depth - 0.88)
            } else {
                1.
            };
            let amount = grain * (relief + wear) * contrast;
            let pickup = if amount < -0.6 {
                0.4 * ((amount + 0.6) * 2.5).exp()
            } else {
                1. + amount
            };
            return (tone * pickup).min(1.);
        }
        return (tone * (1. + grain * (relief + wear))).clamp(0., 1.);
    }
    let streak = noise((8192. + track).abs(), (u + v) / 48.) * 0.46
        + noise((4096. + track / 3.6).abs(), (u + 2. * v) / 95.) * 0.23;
    // Hard leads leave a finer trace. Compress flecks at the dark end
    // while retaining striations in the direction of travel.
    let relief = tooth * (0.68 + 0.65 * softness) * (1.45 - tone) + streak * (0.94 - 0.45 * tone);
    (tone * (1. + grain * relief)).clamp(0., 1.)
}

/// Borrow the path so validation of a group needs only constant space per mark.
struct Mark<'a> {
    points: &'a [Point],
    rgb: [u8; 3],
    opacity: f32,
    buildup: bool,
    lead: Lead,
}

fn validate_path(points: &[Point], radius: f32, opacity: f32, w: u32, h: u32) -> Result<()> {
    ensure!(
        points.len() >= 2
            && points.iter().all(|p| (0.0..=w as f32 + 0.01).contains(&p.x)
                && (0.0..=h as f32 + 0.01).contains(&p.y)
                && (0.0..=1.).contains(&p.pressure)),
        "invalid graphite path"
    );
    ensure!(radius > 0. && radius <= 2048. && (0.0..=1.).contains(&opacity),
        "invalid graphite settings");
    Ok(())
}

enum Action<'a> {
    Draw(Mark<'a>),
    Rub(&'a [Point], f32, f32),
    Lift(&'a [Point], f32, f32, u8),
}

impl<'a> Action<'a> {
    fn prepare(cmd: &'a DrawCommand, w: u32, h: u32) -> Result<Self> {
        if let DrawCommand::GraphiteLift { points, radius, opacity, passes } = cmd {
            validate_path(points, *radius, *opacity, w, h)?;
            ensure!((1..=8).contains(passes), "lift passes must be 1 to 8");
            return Ok(Self::Lift(points, *radius, *opacity, *passes));
        }
        if let DrawCommand::GraphiteSmudge { points, radius, opacity } = cmd {
            validate_path(points, *radius, *opacity, w, h)?;
            return Ok(Self::Rub(points, *radius, *opacity));
        }
        let DrawCommand::Graphite {
            ref points,
            radius,
            ref color,
            opacity,
            softness,
            grain,
            side,
            refined,
            buildup,
            tooth,
            flat,
            imprint,
            fine,
            feather,
            texture,
        } = *cmd
        else {
            anyhow::bail!("expected graphite command");
        };
        validate_path(points, radius, opacity, w, h)?;
        ensure!(
            color.is_ascii()
                // Keep the lead tint positive even for an 8H.
                && (-0.33..=1.).contains(&softness)
                && feather.is_valid()
                && (!buildup || refined)
                && (!flat || (side && tooth.is_some()))
                && (!fine || (refined && !side))
                && (texture == GraphiteTexture::Standard || tooth == Some(0.75))
                && (!imprint || (softness <= 0. && tooth.is_some()))
                && tooth.is_none_or(|v| refined && (0.0..=1.).contains(&v))
                && (0.0..=1.).contains(&grain),
            "invalid graphite settings"
        );
        let rgb = parse_hex_rgb(color)?;
        let scale = w.min(h) as f32 / 640.;
        // Use the same width ramp for both effects, measured on the sheet
        // so supersampling preserves fine lines and intermediate widths.
        let bundle_weight = match texture {
            GraphiteTexture::Textured | GraphiteTexture::Layered => {
                ((radius / scale - 1.5) * 0.5).clamp(0., 1.)
            }
            _ => 0.,
        };
        let settling = if texture == GraphiteTexture::Layered && grain > 0. {
            0.82 * softness.max(0.) * bundle_weight
        } else {
            0.
        };
        let lead = Lead {
            radius,
            softness,
            side,
            refined,
            grain,
            tooth,
            flat,
            imprint,
            fine,
            feather: feather.sides(),
            texture,
            scale,
            bundle_weight,
            settling,
            lift_start: f32::NEG_INFINITY,
            lift_end: f32::INFINITY,
        };
        Ok(Self::Draw(Mark {
            points,
            rgb,
            opacity,
            buildup,
            lead,
        }))
    }
}

impl Canvas {
    /// Graphite never switches layers. Resolve every fallible input before the
    /// first pixel or deposit changes, then paint in order without staging a page.
    pub(super) fn paint_graphite(&mut self, commands: &[DrawCommand]) -> Result<()> {
        let marks = commands
            .iter()
            .map(|cmd| Action::prepare(cmd, self.width, self.height))
            .collect::<Result<Vec<_>>>()?;
        let layer_index = self
            .layers
            .iter()
            .position(|l| l.name == self.active_layer)
            .ok_or(super::StorySeedError::NoLayers)?;
        for action in marks {
            match action {
                Action::Draw(mark) => {
                    if mark.lead.tooth.is_none() {
                        self.graphite_beds.remove(&self.active_layer);
                    }
                    if mark.opacity != 0. {
                        self.paint_mark(mark, layer_index);
                    }
                }
                Action::Lift(points, radius, opacity, passes) => {
                    if let Some(bed) = self.graphite_beds.get_mut(&self.active_layer) {
                        lift::apply(&mut self.layers[layer_index].pixels, bed, points, radius, opacity, passes);
                    }
                }
                Action::Rub(points, radius, opacity) => {
                    if let Some(bed) = self.graphite_beds.get_mut(&self.active_layer) {
                        smudge::drag(&mut self.layers[layer_index].pixels, bed,
                            self.width as usize, points, radius, opacity);
                    }
                }
            }
        }
        Ok(())
    }

    fn paint_mark(&mut self, mark: Mark<'_>, layer_index: usize) {
        let Mark {
            points,
            rgb,
            opacity,
            buildup,
            mut lead,
        } = mark;
        let (w, h) = (self.width as usize, self.height as usize);
        let radius = lead.radius;
        let mut path = segments(points);
        if lead.flat {
            prepare_flat(&mut path, radius);
        }
        if let Some(s) = path.first().filter(|s| s.a.pressure == 0.) {
            lead.lift_start = s.offset;
        }
        if let Some(s) = path.last().filter(|s| s.b.pressure == 0.) {
            lead.lift_end = s.offset + s.length;
        }
        let loop_length = match (path.first(), path.last()) {
            (Some(a), Some(b)) if a.prev.is_some() => b.offset + b.length - a.offset,
            _ => f32::INFINITY,
        };
        let layer = &mut self.layers[layer_index];
        let mut bed = lead.tooth.map(|depth| {
            let surface = self
                .graphite_beds
                .entry(self.active_layer.clone())
                .or_insert_with(|| Bed {
                    deposits: vec![Deposit::default(); w * h],
                    ground: lift::Ground::new(w, h),
                });
            (surface, depth)
        });
        // Limit scratch space even for a diagonal running across a large page.
        const BAND: usize = 32;
        let mut rows = Vec::new();
        let mut visits = Vec::new();
        let mut active = Vec::new();
        let margin = radius + 0.5;
        let low = points
            .iter()
            .map(|p| (p.y - radius - 0.5) as usize)
            .min()
            .unwrap();
        let high = points
            .iter()
            .map(|p| (p.y + radius + 0.5).ceil() as usize)
            .max()
            .unwrap()
            .min(h);
        for top in (low..high).step_by(BAND) {
            // A hairline may occupy only a few columns on an 8K page. Limit
            // scratch and clearing to the span touched by this band, keeping
            // absolute coordinates and the original order of repeated visits.
            let bottom = high.min(top + BAND);
            let (mut left, mut right) = (w, 0);
            active.clear();
            for segment in &path {
                let (a, b) = (segment.a, segment.b);
                if a.y.min(b.y) - margin >= bottom as f32 || a.y.max(b.y) + margin <= top as f32 {
                    continue;
                }
                active.push(segment);
                left = left.min((a.x.min(b.x) - margin) as usize);
                right = right.max((a.x.max(b.x) + margin).ceil() as usize);
            }
            right = right.min(w);
            if left >= right {
                continue;
            }
            let stride = right - left;
            rows.clear();
            rows.resize(stride * (bottom - top), Contact::default());
            if buildup {
                visits.clear();
                visits.resize(rows.len(), Visits::default());
            }
            for segment in &active {
                lead.sweep(segment, top, &mut rows, left..right, &mut visits);
            }
            for (i, &contact) in rows.iter().enumerate() {
                if contact.load <= 0. {
                    continue;
                }
                let (x, y) = (left + i % stride, top + i / stride);
                let pixel = y * w + x;
                let coat = if buildup {
                    visits[i].finish(contact, loop_length, &lead, x, y)
                } else {
                    let mut coat = Coat::default();
                    coat.add(&lead, contact, x, y, 1.);
                    coat
                };
                let coverage = match &mut bed {
                    Some((surface, depth)) => {
                        surface.ground.remember(&layer.pixels, x, y);
                        let deposit = &mut surface.deposits[pixel];
                        let value = coat.settled(&lead, *deposit);
                        255. * deposit.mark(value, opacity, &lead, *depth, (x, y))
                    }
                    None => 255. * opacity * coat.pigment,
                };
                let alpha = coverage.round() as u8;
                alpha_blend_pixel(
                    &mut layer.pixels,
                    pixel * 4,
                    [rgb[0], rgb[1], rgb[2], alpha],
                    BlendMode::Normal,
                );
            }
        }
    }
}
