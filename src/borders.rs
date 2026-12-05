//! Border styles. A border is a shape object whose outline is drawn by its style; it
//! follows the object's box, so it can sit around the whole label or around one part.
//!
//! Every style is drawn from the box size and the object's line width, in pixels, so it
//! stays crisp at any print resolution.
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug, Hash)]
pub enum BorderStyle {
    SolidThin,
    SolidMedium,
    SolidThick,
    Dashed,
    Dotted,
    DashDot,
    Double,
    Rounded,
    Pill,
    RoundedDouble,
    TicketNotch,
    TicketCorners,
    BoldFrame,
    TripleLine,
    ShadowBox,
    HairlineInset,
    Octagon,
    CornerBrackets,
    CornerDots,
    DecoCorner,
    DiamondCorners,
    Beaded,
    DoubleBead,
    Scallop,
    Zigzag,
    Rope,
    Wavy,
    OrnateCorner,
    IndustrialPlate,
    Crosshair,
    Rivets,
    CautionStripes,
    HatchBand,
}

pub const CATEGORIES: &[&str] = &[
    "Basic",
    "Label",
    "Frame",
    "Decorative",
    "Ornate",
    "Industrial",
    "Safety",
];

use BorderStyle::*;
impl BorderStyle {
    pub const ALL: &'static [Self] = &[
        SolidThin,
        SolidMedium,
        SolidThick,
        Dashed,
        Dotted,
        DashDot,
        Double,
        Rounded,
        Pill,
        RoundedDouble,
        TicketNotch,
        TicketCorners,
        BoldFrame,
        TripleLine,
        ShadowBox,
        HairlineInset,
        Octagon,
        CornerBrackets,
        CornerDots,
        DecoCorner,
        DiamondCorners,
        Beaded,
        DoubleBead,
        Scallop,
        Zigzag,
        Rope,
        Wavy,
        OrnateCorner,
        IndustrialPlate,
        Crosshair,
        Rivets,
        CautionStripes,
        HatchBand,
    ];

    /// (id, name, category, line width in mm when added)
    fn info(self) -> (&'static str, &'static str, &'static str, f32) {
        match self {
            SolidThin => ("solid-thin", "Solid thin", "Basic", 0.25),
            SolidMedium => ("solid-medium", "Solid medium", "Basic", 0.5),
            SolidThick => ("solid-thick", "Solid thick", "Basic", 1.0),
            Dashed => ("dashed", "Dashed", "Basic", 0.4),
            Dotted => ("dotted", "Dotted", "Basic", 0.4),
            DashDot => ("dash-dot", "Dash and dot", "Basic", 0.4),
            Double => ("double", "Double line", "Basic", 0.3),
            Rounded => ("rounded", "Rounded", "Label", 0.4),
            Pill => ("pill", "Pill", "Label", 0.4),
            RoundedDouble => ("rounded-double", "Rounded double", "Label", 0.3),
            TicketNotch => ("ticket-notch", "Ticket notch", "Label", 0.4),
            TicketCorners => ("ticket-corners", "Ticket corners", "Label", 0.4),
            BoldFrame => ("bold-frame", "Bold frame", "Frame", 0.4),
            TripleLine => ("triple-line", "Triple line", "Frame", 0.25),
            ShadowBox => ("shadow-box", "Shadow box", "Frame", 0.35),
            HairlineInset => ("hairline-inset", "Hairline inset", "Frame", 0.4),
            Octagon => ("octagon", "Cut corners", "Frame", 0.5),
            CornerBrackets => ("corner-brackets", "Corner brackets", "Decorative", 0.5),
            CornerDots => ("corner-dots", "Corner dots", "Decorative", 0.3),
            DecoCorner => ("deco-corner", "Deco corners", "Decorative", 0.4),
            DiamondCorners => ("diamond-corners", "Diamond corners", "Decorative", 0.3),
            Beaded => ("beaded", "Beaded", "Ornate", 0.3),
            DoubleBead => ("double-bead", "Line and beads", "Ornate", 0.3),
            Scallop => ("scallop", "Scallop", "Ornate", 0.35),
            Zigzag => ("zigzag", "Zigzag", "Ornate", 0.3),
            Rope => ("rope", "Rope", "Ornate", 0.3),
            Wavy => ("wavy", "Wave", "Ornate", 0.35),
            OrnateCorner => ("ornate-corner", "Curled corners", "Ornate", 0.3),
            IndustrialPlate => ("industrial-plate", "Name plate", "Industrial", 0.4),
            Crosshair => ("crosshair", "Crosshair marks", "Industrial", 0.3),
            Rivets => ("rivets", "Rivets", "Industrial", 0.6),
            CautionStripes => ("caution-stripes", "Caution stripes", "Safety", 0.3),
            HatchBand => ("hatch-band", "Hazard bands", "Safety", 0.3),
        }
    }
    pub fn id(self) -> &'static str {
        self.info().0
    }
    pub fn name(self) -> &'static str {
        self.info().1
    }
    pub fn category(self) -> &'static str {
        self.info().2
    }
    /// Line width the style is designed around.
    pub fn stroke_mm(self) -> f32 {
        self.info().3
    }
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|s| s.id() == id)
    }
}

type P = (f32, f32);

/// What a style draws, in pixels inside the object's box.
pub enum Mark {
    /// A line through the points; closed joins the last point to the first.
    Path {
        points: Vec<P>,
        closed: bool,
        width: f32,
    },
    /// A filled shape.
    Fill(Vec<P>),
    /// Diagonal stripes in a band of this width along the edges (all four, or top and bottom).
    Stripes {
        band: f32,
        period: f32,
        all_sides: bool,
    },
}

fn path(points: Vec<P>, width: f32) -> Mark {
    Mark::Path {
        points,
        closed: true,
        width,
    }
}
fn open(points: Vec<P>, width: f32) -> Mark {
    Mark::Path {
        points,
        closed: false,
        width,
    }
}
fn rect(l: f32, t: f32, r: f32, b: f32) -> Vec<P> {
    vec![(l, t), (r, t), (r, b), (l, b)]
}
fn arc(
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    from: f32,
    to: f32,
    steps: usize,
) -> impl Iterator<Item = P> {
    (0..=steps).map(move |i| {
        let a = from + (to - from) * i as f32 / steps as f32;
        (cx + rx * a.cos(), cy + ry * a.sin())
    })
}
fn circle(cx: f32, cy: f32, r: f32) -> Vec<P> {
    let steps = ((r * 1.5) as usize).clamp(10, 48);
    arc(cx, cy, r, r, 0., 2. * PI, steps).take(steps).collect()
}
fn rounded(l: f32, t: f32, r: f32, b: f32, radius: f32) -> Vec<P> {
    let radius = radius.min((r - l) / 2.).min((b - t) / 2.).max(0.);
    let mut p = Vec::new();
    p.extend(arc(
        r - radius,
        t + radius,
        radius,
        radius,
        -PI / 2.,
        0.,
        10,
    ));
    p.extend(arc(r - radius, b - radius, radius, radius, 0., PI / 2., 10));
    p.extend(arc(l + radius, b - radius, radius, radius, PI / 2., PI, 10));
    p.extend(arc(
        l + radius,
        t + radius,
        radius,
        radius,
        PI,
        PI * 1.5,
        10,
    ));
    p
}
/// The four edges of a rectangle, clockwise: (start, end, outward normal).
fn edges(l: f32, t: f32, r: f32, b: f32) -> [(P, P, P); 4] {
    [
        ((l, t), (r, t), (0., -1.)),
        ((r, t), (r, b), (1., 0.)),
        ((r, b), (l, b), (0., 1.)),
        ((l, b), (l, t), (-1., 0.)),
    ]
}
fn length(a: P, b: P) -> f32 {
    ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt()
}
fn lerp(a: P, b: P, t: f32) -> P {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}
/// Points spaced evenly along each edge of a rectangle, corners included once.
fn along_rect(l: f32, t: f32, r: f32, b: f32, spacing: f32) -> Vec<P> {
    let mut out = Vec::new();
    for (a, z, _) in edges(l, t, r, b) {
        let n = (length(a, z) / spacing).round().max(1.) as usize;
        out.extend((0..n).map(|i| lerp(a, z, i as f32 / n as f32)));
    }
    out
}
/// Splits a closed outline into dashes `on` long with `off` gaps (a zero `on` gives dots).
fn dashes(outline: &[P], pattern: &[(f32, f32)]) -> Vec<Vec<P>> {
    let mut segments: Vec<(P, P)> = Vec::new();
    for i in 0..outline.len() {
        segments.push((outline[i], outline[(i + 1) % outline.len()]));
    }
    let total: f32 = segments.iter().map(|&(a, b)| length(a, b)).sum();
    let period: f32 = pattern.iter().map(|(on, off)| on + off).sum();
    if period <= 0. || total <= 0. {
        return vec![outline.to_vec()];
    }
    // Stretch the pattern so it closes without a stub.
    let repeats = (total / period).round().max(1.);
    let scale = total / (repeats * period);
    let point_at = |d: f32| {
        let mut d = d.rem_euclid(total);
        for &(a, b) in &segments {
            let len = length(a, b);
            if d <= len && len > 0. {
                return lerp(a, b, d / len);
            }
            d -= len;
        }
        segments[0].0
    };
    let mut out = Vec::new();
    let mut d = 0.;
    for _ in 0..repeats as usize {
        for &(on, off) in pattern {
            let (on, off) = (on * scale, off * scale);
            let steps = ((on / 4.).ceil() as usize).max(1);
            out.push(
                (0..=steps)
                    .map(|i| point_at(d + on * i as f32 / steps as f32))
                    .collect(),
            );
            d += on + off;
        }
    }
    out
}
fn corner_l(cx: f32, cy: f32, dx: f32, dy: f32, arm: f32) -> Vec<P> {
    vec![(cx + dx * arm, cy), (cx, cy), (cx, cy + dy * arm)]
}
/// A wave or zigzag following a rectangle, `depth` outward at its peaks.
fn waved(l: f32, t: f32, r: f32, b: f32, period: f32, depth: f32, smooth: bool) -> Vec<P> {
    let mut out = Vec::new();
    for (a, z, n) in edges(l, t, r, b) {
        let waves = (length(a, z) / period).round().max(1.) as usize;
        let samples = if smooth { waves * 12 } else { waves * 2 };
        for j in 0..samples {
            let f = j as f32 / samples as f32;
            let lift = if smooth {
                depth * (1. - (2. * PI * f * waves as f32).cos()) / 2.
            } else if j % 2 == 1 {
                depth
            } else {
                0.
            };
            let p = lerp(a, z, f);
            out.push((p.0 + n.0 * lift, p.1 + n.1 * lift));
        }
    }
    out
}

/// What `style` draws in a `w × h` box with lines `s` pixels wide.
pub fn marks(style: BorderStyle, w: f32, h: f32, s: f32) -> Vec<Mark> {
    let s = s.max(1.);
    let short = w.min(h);
    // The size of corner pieces, beads and bands, from the box and the line width.
    let k = (short * 0.07).max(s * 2.5).min(short * 0.2);
    let hs = s / 2.;
    let (r, b) = (w - hs, h - hs);
    let mut m = Vec::new();
    match style {
        SolidThin | SolidMedium | SolidThick => m.push(path(rect(hs, hs, r, b), s)),
        Dashed => {
            for d in dashes(&rect(hs, hs, r, b), &[(s * 4. + 2., s * 2.5 + 2.)]) {
                m.push(open(d, s));
            }
        }
        Dotted => {
            let rad = (s * 0.6).max(1.);
            for (x, y) in along_rect(rad, rad, w - rad, h - rad, rad * 3.2) {
                m.push(Mark::Fill(circle(x, y, rad)));
            }
        }
        DashDot => {
            for d in dashes(
                &rect(hs, hs, r, b),
                &[(s * 5. + 2., s * 2. + 1.5), (0., s * 2. + 1.5)],
            ) {
                m.push(open(d, s));
            }
        }
        Double => {
            let gap = s * 2.5;
            m.push(path(rect(hs, hs, r, b), s));
            m.push(path(rect(hs + gap, hs + gap, r - gap, b - gap), s));
        }
        Rounded => m.push(path(rounded(hs, hs, r, b, k * 1.5), s)),
        Pill => m.push(path(rounded(hs, hs, r, b, short / 2.), s)),
        RoundedDouble => {
            let gap = s * 2.5;
            m.push(path(rounded(hs, hs, r, b, k * 1.5), s));
            m.push(path(
                rounded(hs + gap, hs + gap, r - gap, b - gap, (k * 1.5 - gap).max(s)),
                s,
            ));
        }
        TicketNotch => {
            // Half-round notches in the middle of the two short sides.
            let n = (h * 0.12).max(s * 2.);
            let cy = h / 2.;
            let mut p = vec![(hs, hs), (r, hs), (r, cy - n)];
            p.extend(arc(r, cy, n, n, -PI / 2., -PI * 1.5, 12));
            p.extend([(r, b), (hs, b), (hs, cy + n)]);
            p.extend(arc(hs, cy, n, n, PI / 2., -PI / 2., 12));
            m.push(path(p, s));
        }
        TicketCorners => {
            // Corners cut in as quarter circles.
            let c = k * 1.4;
            let mut p = Vec::new();
            p.extend(arc(hs, hs, c, c, 0., PI / 2., 8));
            p.extend(arc(hs, b, c, c, -PI / 2., 0., 8));
            p.extend(arc(r, b, c, c, PI, PI * 1.5, 8));
            p.extend(arc(r, hs, c, c, PI / 2., PI, 8));
            // Clockwise order: top-left, then round the box.
            p.reverse();
            m.push(path(p, s));
        }
        BoldFrame => {
            let wide = s * 3.;
            m.push(path(
                rounded(wide / 2., wide / 2., w - wide / 2., h - wide / 2., k),
                wide,
            ));
        }
        TripleLine => {
            let gap = s * 2.2;
            m.push(path(
                rect(s * 0.75, s * 0.75, w - s * 0.75, h - s * 0.75),
                s * 1.5,
            ));
            for i in 1..3 {
                let inset = s * 0.75 + gap * i as f32;
                m.push(path(
                    rect(inset, inset, w - inset, h - inset),
                    s * if i == 1 { 1. } else { 0.6 },
                ));
            }
        }
        ShadowBox => {
            let sh = (k * 0.6).max(s * 2.);
            m.push(path(rect(hs, hs, w - sh - hs, h - sh - hs), s));
            m.push(Mark::Fill(vec![
                (w - sh, sh),
                (w, sh),
                (w, h),
                (sh, h),
                (sh, h - sh),
                (w - sh, h - sh),
            ]));
        }
        HairlineInset => {
            let wide = s * 2.;
            m.push(path(
                rect(wide / 2., wide / 2., w - wide / 2., h - wide / 2.),
                wide,
            ));
            let inset = wide + k * 0.7;
            m.push(path(
                rect(inset, inset, w - inset, h - inset),
                (s * 0.5).max(1.),
            ));
        }
        Octagon => {
            let c = k * 1.6;
            m.push(path(
                vec![
                    (hs + c, hs),
                    (r - c, hs),
                    (r, hs + c),
                    (r, b - c),
                    (r - c, b),
                    (hs + c, b),
                    (hs, b - c),
                    (hs, hs + c),
                ],
                s,
            ));
        }
        CornerBrackets => {
            let arm = short * 0.22;
            for (cx, cy, dx, dy) in [
                (hs, hs, 1., 1.),
                (r, hs, -1., 1.),
                (r, b, -1., -1.),
                (hs, b, 1., -1.),
            ] {
                m.push(open(corner_l(cx, cy, dx, dy, arm), s));
            }
        }
        CornerDots => {
            let dot = (k * 0.45).max(s * 1.5);
            let inset = dot;
            m.push(path(rect(inset, inset, w - inset, h - inset), s));
            for (x, y) in rect(inset, inset, w - inset, h - inset) {
                m.push(Mark::Fill(circle(x, y, dot)));
            }
        }
        DecoCorner => {
            let arm = short * 0.2;
            let gap = s * 2.5;
            for (cx, cy, dx, dy) in [
                (hs, hs, 1., 1.),
                (r, hs, -1., 1.),
                (r, b, -1., -1.),
                (hs, b, 1., -1.),
            ] {
                m.push(open(corner_l(cx, cy, dx, dy, arm), s * 1.5));
                m.push(open(
                    corner_l(cx + dx * gap, cy + dy * gap, dx, dy, arm * 0.6),
                    s,
                ));
            }
        }
        DiamondCorners => {
            let d = (k * 0.8).max(s * 3.);
            let inset = d;
            m.push(path(rect(inset, inset, w - inset, h - inset), s));
            for (x, y) in rect(inset, inset, w - inset, h - inset) {
                m.push(Mark::Fill(vec![
                    (x, y - d),
                    (x + d, y),
                    (x, y + d),
                    (x - d, y),
                ]));
            }
        }
        Beaded => {
            let rad = (k * 0.35).max(s);
            for (x, y) in along_rect(rad, rad, w - rad, h - rad, rad * 2.6) {
                m.push(Mark::Fill(circle(x, y, rad)));
            }
        }
        DoubleBead => {
            m.push(path(rect(hs, hs, r, b), s));
            let rad = (k * 0.25).max(s * 0.8);
            let inset = s + rad * 2.2;
            for (x, y) in along_rect(inset, inset, w - inset, h - inset, rad * 3.) {
                m.push(Mark::Fill(circle(x, y, rad)));
            }
        }
        Scallop => {
            // Half-round bumps whose outer edge meets the box.
            let depth = k * 0.75;
            let inset = depth + hs;
            let (l2, t2, r2, b2) = (inset, inset, w - inset, h - inset);
            let mut p = Vec::new();
            for (a, z, n) in edges(l2, t2, r2, b2) {
                let bumps = (length(a, z) / (depth * 2.6)).round().max(1.) as usize;
                for i in 0..bumps {
                    let (f0, f1) = (i as f32 / bumps as f32, (i + 1) as f32 / bumps as f32);
                    for j in 0..10 {
                        let f = j as f32 / 10.;
                        let base = lerp(a, z, f0 + (f1 - f0) * f);
                        let lift = depth * (PI * f).sin();
                        p.push((base.0 + n.0 * lift, base.1 + n.1 * lift));
                    }
                }
            }
            m.push(path(p, s));
        }
        Zigzag => {
            let depth = k * 0.6;
            let inset = depth + hs;
            m.push(path(
                waved(
                    inset,
                    inset,
                    w - inset,
                    h - inset,
                    depth * 1.6,
                    depth,
                    false,
                ),
                s,
            ));
        }
        Wavy => {
            let depth = k * 0.5;
            let inset = depth + hs;
            m.push(path(
                waved(inset, inset, w - inset, h - inset, depth * 4., depth, true),
                s,
            ));
        }
        Rope => {
            let band = (k * 0.9).max(s * 4.);
            m.push(path(rect(hs, hs, r, b), s));
            m.push(path(
                rect(band - hs, band - hs, w - band + hs, h - band + hs),
                s,
            ));
            for (a, z, n) in edges(hs, hs, r, b) {
                let len = length(a, z);
                let dir = ((z.0 - a.0) / len, (z.1 - a.1) / len);
                let step = band * 0.55;
                let count = ((len - band * 2.) / step).floor().max(0.) as usize;
                for i in 0..=count {
                    let d = band + i as f32 * step - band * 0.3;
                    let p0 = (a.0 + dir.0 * d - n.0 * hs, a.1 + dir.1 * d - n.1 * hs);
                    let reach = band - s;
                    let p1 = (
                        p0.0 + dir.0 * band * 0.6 - n.0 * reach,
                        p0.1 + dir.1 * band * 0.6 - n.1 * reach,
                    );
                    m.push(open(vec![p0, p1], s));
                }
            }
        }
        OrnateCorner => {
            let inset = k * 0.9;
            m.push(path(rect(hs, hs, r, b), s));
            m.push(path(
                rect(inset, inset, w - inset, h - inset),
                (s * 0.6).max(1.),
            ));
            let curl = short * 0.16;
            for (cx, cy, start) in [
                (inset, inset, 0.),
                (w - inset, inset, PI / 2.),
                (w - inset, h - inset, PI),
                (inset, h - inset, PI * 1.5),
            ] {
                m.push(open(
                    arc(cx, cy, curl, curl, start, start + PI / 2., 14).collect(),
                    s,
                ));
                m.push(open(
                    arc(cx, cy, curl * 0.6, curl * 0.6, start, start + PI / 2., 10).collect(),
                    s * 0.8,
                ));
                let mid = start + PI / 4.;
                m.push(Mark::Fill(circle(
                    cx + curl * 1.25 * mid.cos(),
                    cy + curl * 1.25 * mid.sin(),
                    (s * 1.3).max(1.5),
                )));
            }
        }
        IndustrialPlate => {
            let wide = s * 1.5;
            m.push(path(
                rounded(wide / 2., wide / 2., w - wide / 2., h - wide / 2., k),
                wide,
            ));
            let screw = (k * 0.4).max(s * 2.);
            let at = wide + screw * 1.6;
            for (x, y) in rect(at, at, w - at, h - at) {
                m.push(path(circle(x, y, screw), s));
                m.push(open(
                    vec![
                        (x - screw * 0.6, y - screw * 0.6),
                        (x + screw * 0.6, y + screw * 0.6),
                    ],
                    s,
                ));
            }
        }
        Crosshair => {
            let arm = (k * 1.1).max(s * 4.);
            let at = arm + hs;
            for (x, y) in rect(at, at, w - at, h - at) {
                m.push(open(vec![(x - arm, y), (x + arm, y)], s));
                m.push(open(vec![(x, y - arm), (x, y + arm)], s));
                m.push(path(circle(x, y, arm * 0.55), s));
            }
        }
        Rivets => {
            let wide = s * 1.2;
            m.push(path(
                rect(wide / 2., wide / 2., w - wide / 2., h - wide / 2.),
                wide,
            ));
            let rad = (k * 0.3).max(s);
            let inset = wide + rad * 2.;
            for (x, y) in along_rect(inset, inset, w - inset, h - inset, (k * 4.).max(rad * 6.)) {
                m.push(Mark::Fill(circle(x, y, rad)));
            }
        }
        CautionStripes => {
            let band = (k * 1.1).max(s * 5.);
            m.push(Mark::Stripes {
                band,
                period: band * 1.1,
                all_sides: true,
            });
            m.push(path(rect(hs, hs, r, b), s));
            m.push(path(rect(band, band, w - band, h - band), s));
        }
        HatchBand => {
            let band = (k * 1.3).max(s * 5.);
            m.push(Mark::Stripes {
                band,
                period: band * 1.1,
                all_sides: false,
            });
            m.push(path(rect(hs, hs, r, b), s));
            m.push(open(vec![(hs, band), (r, band)], s));
            m.push(open(vec![(hs, h - band), (r, h - band)], s));
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ids_are_unique_and_round_trip() {
        let mut seen = std::collections::HashSet::new();
        for &s in BorderStyle::ALL {
            assert!(seen.insert(s.id()), "{}", s.id());
            assert_eq!(BorderStyle::from_id(s.id()), Some(s));
            assert!(CATEGORIES.contains(&s.category()));
            assert!(!marks(s, 400., 240., 3.).is_empty());
            // Tiny boxes must not panic or produce nothing.
            assert!(!marks(s, 12., 8., 1.).is_empty());
        }
        for c in CATEGORIES {
            assert!(BorderStyle::ALL.iter().any(|s| s.category() == *c));
        }
    }
}
