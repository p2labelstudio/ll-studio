//! A look at the label before it prints: things that waste a roll. It only warns, and
//! names the object, so the person decides.
use crate::model::{BarcodeFormat, Calibration, Element, GridCell, Kind, Project, ShapeKind};
use crate::render;
use crate::fonts::LabelFont;

/// Where and how finely the label prints. Bars are whole dots wide, so another resolution
/// gives other bars and other gaps.
#[derive(Clone, Copy, Debug)]
pub struct Printing {
    pub dpi: f32,
    /// The label's and the printer's own shift.
    pub calibration: Calibration,
}

impl Default for Printing {
    fn default() -> Self {
        Self { dpi: 203., calibration: Calibration::default() }
    }
}

impl Printing {
    /// Finer than 300 dpi shows nothing new here, and takes long to draw.
    pub fn new(dpi: u32, calibration: Calibration) -> Self {
        Self { dpi: (dpi as f32).clamp(100., 300.), calibration }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Warning {
    /// The object it is about, to select it.
    pub element: usize,
    pub text: String,
    /// The record it is about, by its place in the whole sheet (from 0). None: the first
    /// label, or every one.
    pub record: Option<usize>,
}

/// What a look through a whole run found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// The first record that cannot print. It stops the run.
    pub stop: Option<Warning>,
    pub warnings: Vec<Warning>,
}

/// Looks at every label of a run, for at most about `time`: the first record that cannot
/// print, and what may spoil the others. The fullest records are looked at first, as their
/// words are the ones that do not fit. `cancel` ends it early.
pub fn check_run(project: &Project, pages: &[usize], font: &LabelFont, printing: Printing, time: std::time::Duration, cancel: &std::sync::atomic::AtomicBool) -> Found {
    let until = std::time::Instant::now() + time;
    let over = || cancel.load(std::sync::atomic::Ordering::Relaxed) || std::time::Instant::now() > until;
    let row_of = |page: usize, e: usize| render::data_row_for_element(project, page, &project.elements[e]);
    let named = |page: usize, element: usize, why: &str| {
        let row = row_of(page, element);
        let text = render::record_name(project, row).map_or(why.to_string(), |name| format!("{name}: {why}"));
        let record = project.data.as_ref().map_or(row, |d| d.source_rows.get(row).copied().unwrap_or(row));
        Warning { element, text, record: Some(record) }
    };
    let mut found = Found::default();
    for part in pages.chunks(500) {
        if over() {
            break;
        }
        if let Some(bad) = render::first_bad(project, Calibration::default(), printing.dpi, font, part) {
            found.stop = Some(named(bad.page, bad.element, &bad.why));
            break;
        }
    }
    let Some(&first) = pages.first() else { return found };
    if found.stop.as_ref().is_some_and(|s| s.record == Some(row_of(first, s.element))) {
        return found;
    }
    found.warnings = check(project, first, font, printing);
    // Objects that differ from label to label; the others are done with the first.
    let changing: Vec<usize> = (0..project.elements.len()).filter(|i| project.elements[*i].visible && project.elements[*i].printable && project.elements[*i].content.contains("{{")).collect();
    if changing.is_empty() || pages.len() < 2 {
        return found;
    }
    let mut order: Vec<usize> = Vec::new();
    for i in &changing {
        let e = &project.elements[*i];
        let long = |page: &usize| render::resolved_content(project, e, *page).ok().flatten().map_or(0, |t| t.chars().count());
        let mut by_length: Vec<(usize, usize)> = pages[1..].iter().map(|p| (long(p), *p)).collect();
        by_length.sort_by(|a, b| b.0.cmp(&a.0));
        order.extend(by_length.iter().take(3).map(|(_, p)| *p));
    }
    order.extend_from_slice(&pages[1..]);
    let mut seen = std::collections::HashSet::from([first]);
    order.retain(|p| seen.insert(*p));
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 8);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let at = crate::clock::now();
    // (page, what was found on it) from every thread.
    let looked: Vec<(usize, Vec<Warning>)> = std::thread::scope(|scope| {
        let hands: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let _clock = crate::clock::stop_at(at);
                    let mut mine = Vec::new();
                    while !over() {
                        let Some(page) = order.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) else { break };
                        mine.push((*page, check(project, *page, font, printing)));
                    }
                    mine
                })
            })
            .collect();
        hands.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    let all = looked.len() == order.len();
    for i in changing {
        // On the first label it is named already.
        if found.warnings.iter().any(|w| w.element == i) {
            continue;
        }
        let mut about: Vec<(usize, &Warning)> = looked.iter().filter_map(|(page, w)| w.iter().find(|w| w.element == i).map(|w| (*page, w))).collect();
        about.sort_by_key(|(page, _)| *page);
        if let Some((page, w)) = about.first() {
            let mut warning = named(*page, i, &w.text);
            match about.len() - 1 {
                0 => {}
                _ if !all => warning.text.push_str(". Other records too"),
                1 => warning.text.push_str(". One more record too"),
                n => warning.text.push_str(&format!(". {n} more records too")),
            }
            found.warnings.push(warning);
        }
    }
    found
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
    dpi: f32,
}

fn dark(p: &image::Rgba<u8>) -> bool {
    p[3] > 60 && (u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])) < 600
}

impl Ink {
    fn of(project: &Project, index: usize, e: &Element, row: usize, font: &LabelFont, dpi: f32) -> Option<Self> {
        let bitmap = render::element_bitmap(project, e, row, dpi, Calibration::default(), font).ok()??;
        let (mut left, mut top, mut right, mut bottom) = (u32::MAX, u32::MAX, 0, 0);
        for (x, y, _) in bitmap.image.enumerate_pixels().filter(|(_, _, p)| dark(p)) {
            (left, top) = (left.min(x), top.min(y));
            (right, bottom) = (right.max(x + 1), bottom.max(y + 1));
        }
        if right == 0 {
            return None;
        }
        let mm = |px: i64| px as f32 * 25.4 / dpi;
        Some(Self {
            index,
            left: mm(bitmap.x + i64::from(left)),
            top: mm(bitmap.y + i64::from(top)),
            right: mm(bitmap.x + i64::from(right)),
            bottom: mm(bitmap.y + i64::from(bottom)),
            image: bitmap.image,
            x: bitmap.x,
            y: bitmap.y,
            dpi,
        })
    }

    /// Whether this object prints anything between the given edges (mm) that `over`, drawn on
    /// top of it, does not hide with its own white.
    fn prints_in(&self, [left, top, right, bottom]: [f32; 4], over: Option<&Ink>) -> bool {
        if self.right <= left || self.left >= right || self.bottom <= top || self.top >= bottom {
            return false;
        }
        let px = |mm: f32| (mm * self.dpi / 25.4).round() as i64;
        let (w, h) = (i64::from(self.image.width()), i64::from(self.image.height()));
        let xs = (px(left) - self.x).clamp(0, w)..(px(right) - self.x).clamp(0, w);
        let hidden = |x: i64, y: i64| {
            over.is_some_and(|o| {
                let (x, y) = (x + self.x - o.x, y + self.y - o.y);
                x >= 0 && y >= 0 && x < i64::from(o.image.width()) && y < i64::from(o.image.height()) && o.image.get_pixel(x as u32, y as u32)[3] > 250
            })
        };
        ((px(top) - self.y).clamp(0, h)..(px(bottom) - self.y).clamp(0, h)).any(|y| xs.clone().any(|x| dark(self.image.get_pixel(x as u32, y as u32)) && !hidden(x, y)))
    }
}

/// How an object is called in a warning: its name, else what it says.
fn called(e: &Element, content: &str) -> String {
    let content = if e.kind == Kind::Time { crate::clock::now().format(content).to_string() } else { content.to_string() };
    let words: String = content.lines().next().unwrap_or("").chars().take(24).collect();
    if !e.name.is_empty() {
        format!("“{}”", e.name)
    } else if words.trim().is_empty() || matches!(e.kind, Kind::Image | Kind::Logo) {
        format!("The {}", e.kind.label().to_lowercase())
    } else {
        format!("“{}”", words.trim())
    }
}

/// Whether a text loses words or parts of letters at the edge of its own box.
fn cut_by_its_box(e: &Element, content: &str, font: &LabelFont, dpi: f32) -> bool {
    if !matches!(e.kind, Kind::Text | Kind::Time) || content.trim().is_empty() {
        return false;
    }
    let turned = matches!(e.rotation % 360, 90 | 270);
    let (width, _) = if turned { (e.height, e.width) } else { (e.width, e.height) };
    let mut plain = e.clone();
    // White on black prints its whole box: only the letters are asked about.
    plain.style.inverse = false;
    let room = if e.style.inverse { width - e.font_mm * 0.5 } else { width };
    // A date is measured as it prints; its content is only the pattern.
    let shown = if e.kind == Kind::Time { crate::clock::now().format(content).to_string() } else { content.to_string() };
    let widest = |parts: &mut dyn Iterator<Item = &str>| parts.map(|p| render::measure_text(p, &e.style, e.font_mm, None, font).0).fold(0f32, f32::max);
    // Lines that shrink to fit are never too wide; wrapped ones only when a word is.
    let long = if e.style.fit {
        0.
    } else if e.style.wrap {
        widest(&mut shown.split_whitespace())
    } else {
        widest(&mut shown.lines())
    };
    if long > room + 0.3 {
        return true;
    }
    if e.kind == Kind::Text && render::shrinks_in_height(e, content, font) {
        return false;
    }
    let rows = |e: &Element| {
        let image = render::draw_element(e, content, dpi, font).map(|b| b.image).unwrap_or_default();
        let image = if turned { image::imageops::rotate90(&image) } else { image };
        image.rows().filter(|row| row.clone().any(dark)).count()
    };
    let mut roomy = plain.clone();
    if turned {
        roomy.width = roomy.width * 2. + 10.;
    } else {
        roomy.height = roomy.height * 2. + 10.;
    }
    let room = rows(&roomy);
    if room == 0 {
        return false;
    }
    // A row or two may differ by where the letters fall on the dots.
    rows(&plain) + 2 < room
}

/// How much of its natural width a shrinking text keeps, when that is so little that it is
/// hard to read.
fn squeezed(e: &Element, content: &str, font: &LabelFont) -> Option<f32> {
    if e.kind != Kind::Text || !e.style.fit {
        return None;
    }
    let width = if matches!(e.rotation % 360, 90 | 270) { e.height } else { e.width } - if e.style.inverse { e.font_mm * 0.5 } else { 0. };
    let parts: Vec<&str> = if e.style.wrap { content.split_whitespace().collect() } else { content.lines().collect() };
    let widest = parts.iter().map(|p| render::measure_text(p, &e.style, e.font_mm, None, font).0).fold(0f32, f32::max);
    // What is left counts with the width the letters were set to.
    let left = width / widest.max(0.01);
    (left < 1. && left * e.style.width_scale.min(1.) < 0.55).then_some(left)
}

/// The clear space a code needs before its first bar and after its last, in bars' widths.
fn quiet_zone(format: &BarcodeFormat) -> (f32, f32) {
    match format {
        BarcodeFormat::Ean13 => (11., 7.),
        BarcodeFormat::Ean8 => (7., 7.),
        BarcodeFormat::UpcA => (9., 9.),
        BarcodeFormat::UpcE => (9., 7.),
        BarcodeFormat::Msi | BarcodeFormat::Plessey => (12., 12.),
        // DataBar and Aztec need none; a little keeps them apart from other print.
        BarcodeFormat::DataBar | BarcodeFormat::DataBarLimited | BarcodeFormat::DataBarExpanded | BarcodeFormat::Aztec => (1., 1.),
        BarcodeFormat::DataMatrix | BarcodeFormat::Gs1DataMatrix | BarcodeFormat::MicroPdf417 | BarcodeFormat::MaxiCode => (1., 1.),
        BarcodeFormat::Pdf417 => (2., 2.),
        _ => (10., 10.),
    }
}

/// What may spoil page `row`, at most one warning per object and kind.
pub fn check(project: &Project, row: usize, font: &LabelFont, printing: Printing) -> Vec<Warning> {
    let Printing { dpi, calibration } = printing;
    let inks: Vec<Ink> = (0..project.elements.len())
        .filter(|i| project.elements[*i].visible && project.elements[*i].printable)
        .filter_map(|i| Ink::of(project, i, &project.elements[i], row, font, dpi))
        .collect();
    let mut out = Vec::new();
    for ink in &inks {
        let e = &project.elements[ink.index];
        let content = render::resolved_content(project, e, row).ok().flatten().unwrap_or_default();
        let kind = if e.kind == Kind::Qr { "QR code" } else { "barcode" };
        let name = called(e, &content);
        // A code says little by its content alone.
        let whole = if matches!(e.kind, Kind::Barcode | Kind::Qr) { format!("The {kind} {name}") } else { name.clone() };
        let mut warn = |text: String| out.push(Warning { element: ink.index, text, record: None });
        // Shapes and pictures are often meant to bleed off the edge; words and codes never are.
        let words = !matches!(e.kind, Kind::Rectangle | Kind::Line | Kind::Image | Kind::Logo);
        // On a roll with several labels across, the edge that counts is its own label's.
        let mut cell = project.grid.cell(project.width, project.height, project.grid.cell_at(project.width, project.height, e.x + e.width / 2., e.y + e.height / 2.));
        if e.width > cell.width + 0.5 || e.height > cell.height + 0.5 {
            // Meant for the whole sheet.
            cell = GridCell { x: 0., y: 0., width: project.width, height: project.height };
        }
        let past = |cell: &GridCell, dx: f32, dy: f32| {
            [cell.x - ink.left - dx, cell.y - ink.top - dy, ink.right + dx - cell.x - cell.width, ink.bottom + dy - cell.y - cell.height].into_iter().fold(0f32, f32::max)
        };
        if let Some(letters) = render::letters_problem(e, &content, font) {
            warn(format!("{name}: {letters}"));
        }
        let over = past(&cell, 0., 0.);
        // The shift set for the label or the printer can push it off the paper as well.
        let shifted = past(&GridCell { x: 0., y: 0., width: project.width, height: project.height }, calibration.x, calibration.y);
        if words && over > 0.4 {
            warn(format!("{whole} runs {} off the label", crate::units::about(over)));
        } else if words && shifted > 0.4 {
            warn(format!("{whole} loses {} to the print position. Set it back or move the object", crate::units::about(shifted)));
        } else if cut_by_its_box(e, &content, font, dpi) {
            warn(format!("{name} is cut off: its box is too small for the words"));
        } else if let Some(left) = squeezed(e, &content, font) {
            warn(format!("{name} is squeezed to {:.0}% of its width and hard to read. Make its box wider or the letters smaller", left * 100.));
        }
        // The number printed under a code may be wider than its bars, and may stand anywhere.
        let bars = (e.human_readable && matches!(e.kind, Kind::Barcode | Kind::Qr))
            .then(|| {
                let mut alone = Element { human_readable: false, ..e.clone() };
                // Without its text a QR code would grow into the room the text takes.
                if e.kind == Kind::Qr {
                    let text = render::hr_text_height(e.font_mm) + render::HR_GAP_MM;
                    let side = if matches!(e.rotation % 360, 90 | 270) { &mut alone.width } else { &mut alone.height };
                    *side = (*side - text).max(1.);
                    // The text is under the code: turned, it is at the left or the top.
                    match e.rotation % 360 {
                        90 => alone.x += text,
                        180 => alone.y += text,
                        _ => {}
                    }
                }
                Ink::of(project, ink.index, &alone, row, font, dpi)
            })
            .flatten();
        let drawn = ink;
        let ink = bars.as_ref().unwrap_or(ink);
        // Clear space a scanner needs before and after the code, in millimetres.
        let (before, after, bar) = match e.kind {
            Kind::Barcode => {
                let modules = render::barcode_modules(&e.barcode_format, &content).unwrap_or(100) as f32;
                let bar = (if matches!(e.rotation % 360, 90 | 270) { ink.bottom - ink.top } else { ink.right - ink.left }) / modules;
                let (before, after) = quiet_zone(&e.barcode_format);
                (bar * before, bar * after, bar)
            }
            Kind::Qr => {
                let modules = render::qr_code(e, &content).map_or(29, |c| c.width()) as f32;
                let bar = (ink.right - ink.left) / modules;
                (bar * 4., bar * 4., bar)
            }
            _ => continue,
        };
        if bar < 0.17 {
            warn(format!("The {kind} {name} is very fine and may not scan. Make it larger"));
        }
        if words && over > 0.4 {
            continue;
        }
        // Bars need room at their ends only; square codes all round. Left, top, right, bottom.
        let room = match e.rotation % 360 {
            _ if e.kind == Kind::Qr || e.barcode_format.is_2d() => [before; 4],
            90 => [0., before, 0., after],
            180 => [after, 0., before, 0.],
            270 => [0., after, 0., before],
            _ => [before, 0., after, 0.],
        };
        let free = [ink.left - cell.x, ink.top - cell.y, cell.x + cell.width - ink.right, cell.y + cell.height - ink.bottom];
        // Half a dot is lost when bars become whole dots.
        let short = room.iter().zip(free).filter(|(room, free)| **room > 0. && free + 0.07 < **room).map(|(room, _)| *room).fold(0f32, f32::max);
        if short > 0. {
            warn(format!("The {kind} {name} is too close to the edge to scan well. Leave {}, or make it smaller", crate::units::about(short)));
        }
        let near = inks.iter().filter(|o| o.index != ink.index).find(|o| {
            let room = room.map(|r| (r - 0.07).max(0.));
            let around = [ink.left - room[0], ink.top - room[1], ink.right + room[2], ink.bottom + room[3]];
            o.prints_in(around, (o.index < ink.index).then_some(drawn))
        });
        if let Some(other) = near {
            let o = &project.elements[other.index];
            let text = render::resolved_content(project, o, row).ok().flatten().unwrap_or_default();
            let what = if matches!(o.kind, Kind::Rectangle) && matches!(o.shape, ShapeKind::Border(_)) { "The border".to_string() } else { called(o, &text) };
            let over_it = other.prints_in([ink.left, ink.top, ink.right, ink.bottom], (other.index < ink.index).then_some(drawn));
            warn(format!("{what} {} the {kind} {name}", if over_it { "prints over" } else { "is too close to" }));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font() -> LabelFont {
        render::load_font().unwrap()
    }

    fn label(elements: Vec<Element>) -> Project {
        Project { width: 60., height: 40., elements, ..Default::default() }
    }

    fn texts(p: &Project) -> Vec<String> {
        check(p, 0, &font(), Printing::default()).into_iter().map(|w| w.text).collect()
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
    fn codes_get_the_clear_space_their_kind_needs() {
        let code = |format: BarcodeFormat, content: &str, x: f32| {
            let mut e = Element::new(Kind::Barcode, content, x, 8., 40., 12.);
            e.barcode_format = format;
            e
        };
        let warned = |e: Element| texts(&label(vec![e])).iter().any(|t| t.contains("too close to the edge"));
        // Bars of about half a millimetre: Code 128 wants five millimetres.
        assert!(warned(code(BarcodeFormat::Code128, "12345678", 2.)));
        assert!(!warned(code(BarcodeFormat::Code128, "12345678", 10.)));
        // An EAN needs more room before its first bar than after its last.
        assert!(!warned(code(BarcodeFormat::Ean13, "8901234567890", 15.)) && warned(code(BarcodeFormat::Ean13, "8901234567890", 1.)));
        let mut turned = code(BarcodeFormat::Ean13, "8901234567890", 15.);
        turned.rotation = 180;
        assert!(warned(Element { x: 19., ..turned.clone() }) && !warned(Element { x: 5., ..turned }));
        // A QR code hides what lies under its white margin; what lies on top prints over it.
        let under = Element::new(Kind::Text, "Under", 22., 14., 10., 5.);
        let qr = Element::new(Kind::Qr, "https://a.test", 18., 8., 20., 20.);
        assert_eq!(texts(&label(vec![under.clone(), qr.clone()])), Vec::<String>::new());
        assert!(texts(&label(vec![qr, under]))[0].contains("prints over"));
    }

    #[test]
    fn the_printer_and_the_label_on_a_roll_decide() {
        // Three dots a bar at 203 dpi, four at 300: narrower there, with more room beside it.
        let mut ean = Element::new(Kind::Barcode, "8901234567890", 3., 8., 35., 12.);
        ean.barcode_format = BarcodeFormat::Ean13;
        let p = label(vec![ean]);
        let edge = |dpi| check(&p, 0, &font(), Printing::new(dpi, Calibration::default())).iter().any(|w| w.text.contains("too close to the edge"));
        assert!(edge(203) && !edge(300));
        // Two labels across: the second one's code is too close to its own label's edge.
        let mut p = label(vec![Element::new(Kind::Barcode, "12345678", 31., 8., 28., 12.)]);
        p.grid.columns = 2;
        assert!(texts(&p)[0].contains("too close to the edge"), "{:?}", texts(&p));
        // A shift set for the printer pushes words off the paper.
        let p = label(vec![Element::new(Kind::Text, "Sourdough", 1., 3., 40., 6.)]);
        let moved = Calibration { x: -3., ..Default::default() };
        assert!(check(&p, 0, &font(), Printing::new(203, moved))[0].text.contains("print position"));
        assert_eq!(texts(&p), Vec::<String>::new());
    }

    #[test]
    fn words_cut_off_by_their_own_box_are_named() {
        let text = |words: &str, w: f32, h: f32, set: fn(&mut Element)| {
            let mut e = Element::new(Kind::Text, words, 4., 4., w, h);
            e.font_mm = 4.;
            (e.style.fit, e.style.wrap) = (false, false);
            set(&mut e);
            texts(&label(vec![e]))
        };
        for (what, found) in [
            ("one line", text("Best before 31/03/2027", 14., 6., |_| {})),
            ("too many lines", text("Flour, water, salt, yeast, butter, sugar and milk", 20., 6., |e| e.style.wrap = true)),
            ("a long word", text("Preservatives", 10., 20., |e| e.style.wrap = true)),
            ("squeezed", text("Best before 31/03/2027", 14., 6., |e| e.style.fit = true)),
            ("a date", text("%A, %d %B %Y", 14., 6., |e| e.kind = Kind::Time)),
            ("turned", text("Best before 31/03/2027", 6., 20., |e| e.rotation = 90)),
        ] {
            assert!(found.len() == 1 && (found[0].contains("cut off") || what == "squeezed" && found[0].contains("hard to read")), "{what}: {found:?}");
        }
        for found in [
            text("Best before 31/03/2027", 30., 6., |e| e.style.fit = true),
            text("Flour, water and salt", 20., 20., |e| e.style.wrap = true),
            text("Typing", 30., 4., |_| {}),
            text("Sale", 20., 6., |e| e.style.inverse = true),
        ] {
            assert_eq!(found, Vec::<String>::new());
        }
    }

    #[test]
    fn ready_made_labels_print_without_a_warning() {
        // Other systems have wider letters than Windows: Verdana stands in for them.
        let fonts = [Some(font()), crate::fonts::resolve("Verdana", false, false)];
        let mut all = Vec::new();
        for font in fonts.iter().flatten() {
            for entry in crate::catalog::entries() {
                all.extend(check(&entry.build(), 0, font, Printing::default()).into_iter().map(|w| format!("{}: {}", entry.id, w.text)));
            }
        }
        assert!(all.is_empty(), "{}", all.join("\n"));
    }

    #[test]
    fn letters_the_font_lacks_are_named() {
        let said = |words: &str| texts(&label(vec![Element::new(Kind::Text, words, 4., 3., 50., 8.)]));
        assert!(said("Prix 5 €, café").is_empty());
        // No text font has a letter for a code point nobody may use.
        let found = said("Tea \u{e123}");
        assert!(found.len() == 1 && found[0].contains("No font on this device has \u{e123}, so a box prints"), "{found:?}");
    }

    /// The first label is fine; others of the run are not.
    #[test]
    fn every_record_of_a_run_is_looked_at() {
        let mut code = Element::new(Kind::Barcode, "{{Code}}", 10., 14., 40., 14.);
        code.barcode_format = BarcodeFormat::Ean13;
        let mut name = Element::new(Kind::Text, "{{Name}}", 4., 3., 20., 6.);
        name.font_mm = 4.;
        (name.style.fit, name.style.wrap) = (false, false);
        let mut p = label(vec![name, code]);
        let mut rows = vec![vec!["Tea".to_string(), "4006381333931".to_string()]; 60];
        rows[40][0] = "Darjeeling first flush, whole leaf".into();
        rows[51][0] = "Lemon, ginger and honey infusion".into();
        p.data = Some(std::sync::Arc::new(crate::data::DataSource { source_rows: vec![], exact: Vec::new(), name: "s".into(), sheet: String::new(), headers: vec!["Name".into(), "Code".into()], rows }));
        let pages: Vec<usize> = (0..60).collect();
        let look = |p: &Project| check_run(p, &pages, &font(), Printing::default(), std::time::Duration::from_secs(60), &Default::default());
        let found = look(&p);
        assert_eq!((found.stop, found.warnings.len()), (None, 1));
        let w = &found.warnings[0];
        assert!(w.element == 0 && w.record == Some(40) && w.text.starts_with("Record 41: “Darjeeling") && w.text.ends_with("One more record too"), "{w:?}");
        std::sync::Arc::make_mut(p.data.as_mut().unwrap()).rows[33][1] = "12".into();
        let found = look(&p);
        let stop = found.stop.unwrap();
        assert!(stop.element == 1 && stop.record == Some(33) && stop.text.starts_with("Record 34: Barcode: EAN-13"), "{stop:?}");
        assert_eq!(found.warnings.len(), 1);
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
        let found = check(&p, 0, &font(), Printing::default());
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
