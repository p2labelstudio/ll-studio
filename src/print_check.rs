//! A look at the label before it prints: things that waste a roll. It only warns, and
//! names the object, so the person decides.
use crate::model::{Calibration, Element, Kind, Project, ShapeKind};
use crate::render;
use ab_glyph::FontArc;

/// Fine enough to see an object cut off by a third of a millimetre, quick enough while editing.
const DPI: f32 = 100.;

#[derive(Clone, Debug, PartialEq)]
pub struct Warning {
    /// The object it is about, to select it.
    pub element: usize,
    pub text: String,
}

/// Where an object really puts ink, in millimetres on the label.
struct Ink {
    index: usize,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    image: image::RgbaImage,
    x: i64,
    y: i64,
}

fn dark(p: &image::Rgba<u8>) -> bool {
    p[3] > 60 && (u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])) < 600
}

impl Ink {
    fn of(project: &Project, index: usize, row: usize, font: &FontArc) -> Option<Self> {
        let e = &project.elements[index];
        let bitmap = render::element_bitmap(project, e, row, DPI, Calibration::default(), font).ok()??;
        let (mut left, mut top, mut right, mut bottom) = (u32::MAX, u32::MAX, 0, 0);
        for (x, y, _) in bitmap.image.enumerate_pixels().filter(|(_, _, p)| dark(p)) {
            (left, top) = (left.min(x), top.min(y));
            (right, bottom) = (right.max(x + 1), bottom.max(y + 1));
        }
        if right == 0 {
            return None;
        }
        let mm = |px: i64| px as f32 * 25.4 / DPI;
        Some(Self {
            index,
            left: mm(bitmap.x + i64::from(left)),
            top: mm(bitmap.y + i64::from(top)),
            right: mm(bitmap.x + i64::from(right)),
            bottom: mm(bitmap.y + i64::from(bottom)),
            image: bitmap.image,
            x: bitmap.x,
            y: bitmap.y,
        })
    }

    /// Whether this object prints anything between the given edges (mm).
    fn prints_in(&self, left: f32, top: f32, right: f32, bottom: f32) -> bool {
        if self.right <= left || self.left >= right || self.bottom <= top || self.top >= bottom {
            return false;
        }
        let px = |mm: f32| (mm * DPI / 25.4).round() as i64;
        let (w, h) = (i64::from(self.image.width()), i64::from(self.image.height()));
        let xs = (px(left) - self.x).clamp(0, w)..(px(right) - self.x).clamp(0, w);
        ((px(top) - self.y).clamp(0, h)..(px(bottom) - self.y).clamp(0, h)).any(|y| xs.clone().any(|x| dark(self.image.get_pixel(x as u32, y as u32))))
    }
}

/// How an object is called in a warning: its name, else what it says.
fn called(e: &Element, content: &str) -> String {
    let words: String = content.lines().next().unwrap_or("").chars().take(24).collect();
    if !e.name.is_empty() {
        format!("“{}”", e.name)
    } else if words.trim().is_empty() || matches!(e.kind, Kind::Image | Kind::Logo) {
        format!("The {}", e.kind.label().to_lowercase())
    } else {
        format!("“{}”", words.trim())
    }
}

/// What may spoil page `row`, at most one warning per object and kind.
pub fn check(project: &Project, row: usize, font: &FontArc) -> Vec<Warning> {
    let inks: Vec<Ink> = (0..project.elements.len())
        .filter(|i| project.elements[*i].visible && project.elements[*i].printable)
        .filter_map(|i| Ink::of(project, i, row, font))
        .collect();
    let mut out = Vec::new();
    for ink in &inks {
        let e = &project.elements[ink.index];
        let content = render::resolved_content(project, e, row).ok().flatten().unwrap_or_default();
        let name = called(e, &content);
        let mut warn = |text: String| out.push(Warning { element: ink.index, text });
        // Shapes and pictures are often meant to bleed off the edge; words and codes never are.
        let words = !matches!(e.kind, Kind::Rectangle | Kind::Line | Kind::Image | Kind::Logo);
        let over = [-ink.left, -ink.top, ink.right - project.width, ink.bottom - project.height].into_iter().fold(0f32, f32::max);
        if words && over > 0.4 {
            warn(format!("{name} runs {over:.1} mm off the label"));
        }
        // Clear space a scanner needs around the code, in millimetres.
        let (clear, bar) = match e.kind {
            Kind::Barcode => {
                let modules = render::barcode_modules(&e.barcode_format, &content).unwrap_or(100) as f32;
                let bar = (if matches!(e.rotation, 90 | 270) { ink.bottom - ink.top } else { ink.right - ink.left }) / modules;
                (bar * if e.barcode_format.is_2d() { 1. } else { 5. }, Some(bar))
            }
            Kind::Qr => {
                let modules = render::qr_code(e, &content).map_or(29, |c| c.width()) as f32;
                let bar = (ink.right - ink.left) / modules;
                (bar * 2., Some(bar))
            }
            _ => continue,
        };
        let kind = if e.kind == Kind::Qr { "QR code" } else { "barcode" };
        if bar.is_some_and(|b| b < 0.17) {
            warn(format!("The {kind} {name} is very fine and may not scan. Make it larger"));
        }
        if words && over > 0.4 {
            continue;
        }
        let turned = matches!(e.rotation, 90 | 270);
        // Bars need room at their ends only; square codes all round.
        let (dx, dy) = match e.kind {
            Kind::Barcode if !e.barcode_format.is_2d() => if turned { (0., clear) } else { (clear, 0.) },
            _ => (clear, clear),
        };
        let edge = [ink.left - dx, ink.top - dy, project.width - ink.right - dx, project.height - ink.bottom - dy];
        if (dx > 0. && (edge[0] < -0.05 || edge[2] < -0.05)) || (dy > 0. && (edge[1] < -0.05 || edge[3] < -0.05)) {
            warn(format!("The {kind} {name} is too close to the edge to scan well. Leave {clear:.1} mm"));
        }
        let near = inks.iter().filter(|o| o.index != ink.index).find(|o| o.prints_in(ink.left - dx, ink.top - dy, ink.right + dx, ink.bottom + dy));
        if let Some(other) = near {
            let o = &project.elements[other.index];
            let text = render::resolved_content(project, o, row).ok().flatten().unwrap_or_default();
            let what = if matches!(o.kind, Kind::Rectangle) && matches!(o.shape, ShapeKind::Border(_)) { "The border".to_string() } else { called(o, &text) };
            let over_it = other.prints_in(ink.left, ink.top, ink.right, ink.bottom);
            warn(format!("{what} {} the {kind} {name}", if over_it { "prints over" } else { "is too close to" }));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font() -> FontArc {
        render::load_font().unwrap()
    }

    fn label(elements: Vec<Element>) -> Project {
        Project { width: 60., height: 40., elements, ..Default::default() }
    }

    fn texts(p: &Project) -> Vec<String> {
        check(p, 0, &font()).into_iter().map(|w| w.text).collect()
    }

    #[test]
    fn a_good_label_has_no_warnings() {
        let mut border = Element::new(Kind::Rectangle, "", 0.5, 0.5, 59., 39.);
        border.stroke_mm = 0.4;
        let p = label(vec![
            border,
            Element::new(Kind::Text, "Sourdough", 4., 3., 40., 6.),
            Element::new(Kind::Barcode, "12345678", 10., 12., 40., 12.),
            Element::new(Kind::Qr, "https://a.test", 22., 26., 11., 11.),
        ]);
        assert_eq!(texts(&p), Vec::<String>::new());
    }

    #[test]
    fn wasted_labels_are_named_before_they_print() {
        let mut long = Element::new(Kind::Text, "Best before 31/03/2027", 45., 3., 14., 6.);
        long.x = 52.;
        let p = label(vec![
            long,
            Element::new(Kind::Barcode, "12345678", 0.2, 12., 59.6, 12.),
            Element::new(Kind::Qr, "https://a.test", 20., 25., 13., 13.),
            Element::new(Kind::Text, "Over the code", 18., 29., 20., 5.),
        ]);
        let found = check(&p, 0, &font());
        let about = |i: usize, part: &str| found.iter().any(|w| w.element == i && w.text.contains(part));
        assert!(about(0, "off the label"), "{found:?}");
        assert!(about(1, "too close to the edge"), "{found:?}");
        assert!(about(2, "prints over"), "{found:?}");
        assert!(!found.iter().any(|w| w.element == 3), "only the code is named: {found:?}");
    }

    #[test]
    fn hidden_objects_and_pictures_may_leave_the_label() {
        let mut hidden = Element::new(Kind::Text, "Note to self", 55., 3., 30., 6.);
        hidden.printable = false;
        let mut band = Element::new(Kind::Rectangle, "", -2., 30., 70., 12.);
        band.fill = true;
        assert_eq!(texts(&label(vec![hidden, band])), Vec::<String>::new());
    }
}
