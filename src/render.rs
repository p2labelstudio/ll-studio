use crate::model::*;
use crate::{fonts::LabelFont, shape::Line};
use ab_glyph::{Font, ScaleFont};
use image::{Rgba, RgbaImage};
use imageproc::{
    drawing::draw_hollow_rect_mut,
    geometric_transformations::{rotate_about_center, Interpolation},
    rect::Rect,
};
use qrcode::{Color, EcLevel, QrCode, Version};
use rxing::{BarcodeFormat as RFormat, MultiFormatWriter, Writer};

const BLACK: Rgba<u8> = Rgba([0, 0, 0, 255]);

pub fn load_font() -> Result<LabelFont, String> {
    crate::fonts::default_face()
        .or_else(|| crate::fonts::resolve("Segoe UI", false, false))
        .ok_or_else(|| "No usable font found (Segoe UI, Arial, DejaVu Sans, Liberation Sans or Noto Sans) to render label text".into())
}

/// Font for a text element, falling back to the application default.
pub fn element_font(style: &TextStyle, fallback: &LabelFont) -> LabelFont {
    if style.family.is_empty() && !style.bold && !style.italic {
        return fallback.clone();
    }
    crate::fonts::resolve(&style.family, style.bold, style.italic)
        .unwrap_or_else(|| fallback.clone())
}

/// What is wrong with the letters of an object, in words for the person who typed them: no
/// font on this device has some of them. `content` is as printed (fields filled in).
pub fn letters_problem(e: &Element, content: &str, fallback: &LabelFont) -> Option<String> {
    let shown = match e.kind {
        Kind::Text | Kind::Table | Kind::ArcText => content.into(),
        Kind::Time => crate::clock::now().format(content).to_string().into(),
        Kind::Barcode if e.human_readable && !e.barcode_format.is_2d() => printed_value(&e.barcode_format, content),
        Kind::Qr if e.human_readable => content.into(),
        _ => return None,
    };
    if shown.is_ascii() {
        return None;
    }
    let missing = crate::shape::missing(&shown, &element_font(&e.style, fallback), e.style.bold, e.style.italic);
    if missing.is_empty() {
        return None;
    }
    let some: Vec<String> = missing.chars().take(4).map(String::from).collect();
    let more = if missing.chars().count() > 4 { "…" } else { "" };
    Some(format!("No font on this device has {}{more}, so a box prints instead. Add a font that has it", some.join(" ")))
}

/// A font at the size and width an object uses it.
struct Pen {
    font: LabelFont,
    bold: bool,
    italic: bool,
    em_px: f32,
    stretch: f32,
}

/// The room a font's lines take: above the baseline, in all, and between two lines.
#[derive(Clone, Copy)]
struct Room {
    ascent: f32,
    height: f32,
    gap: f32,
}

impl Pen {
    fn new(style: &TextStyle, em_px: f32, fallback: &LabelFont) -> Self {
        Self { font: element_font(style, fallback), bold: style.bold, italic: style.italic, em_px, stretch: style.width_scale.clamp(0.2, 5.) }
    }

    fn line(&self, text: &str) -> Line {
        crate::shape::line(text, &self.font, self.bold, self.italic, self.em_px, self.stretch)
    }

    fn width(&self, text: &str) -> f32 {
        self.line(text).width
    }

    /// As much as the tallest font of the lines needs: letters lent by another font may stand
    /// higher or hang lower than the chosen one.
    fn room(&self, lines: &[Line]) -> Room {
        let of = |font: &LabelFont| {
            let scaled = font.as_scaled(crate::shape::px_scale(font, self.em_px, self.stretch));
            (scaled.ascent(), scaled.descent(), scaled.line_gap())
        };
        let (mut ascent, mut descent, gap) = of(&self.font);
        for font in lines.iter().flat_map(|l| l.fonts.iter().skip(1)) {
            let (up, down, _) = of(font);
            (ascent, descent) = (ascent.max(up), descent.min(down));
        }
        Room { ascent, height: ascent - descent, gap }
    }

    /// Faux bold for a font without a real one: how far its letters are smeared.
    fn embolden(&self, font: &LabelFont) -> f32 {
        if self.bold && !font.is_bold() { (self.em_px * 0.04).max(0.5) } else { 0. }
    }
}

fn wrap_lines(pen: &Pen, text: &str, max_width: Option<f32>) -> Vec<String> {
    let mut lines = Vec::new();
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    // A trailing line break does not add an empty line (as in BarTender and Word).
    let text = text.trim_end_matches(['\n', ' ']);
    for paragraph in text.split('\n') {
        let Some(max) = max_width else {
            lines.push(paragraph.to_string());
            continue;
        };
        let mut line = String::new();
        for word in paragraph.split(' ') {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if pen.width(&candidate) <= max {
                line = candidate;
                continue;
            }
            // Writing without spaces goes on in the same line, as far as it fits.
            let breaks = crate::shape::breaks(word);
            if breaks.is_empty() {
                if line.is_empty() {
                    line = candidate;
                } else {
                    lines.push(std::mem::replace(&mut line, word.to_string()));
                }
                continue;
            }
            if !line.is_empty() {
                line.push(' ');
            }
            let mut from = 0;
            for to in breaks.into_iter().chain([word.len()]) {
                let part = &word[from..to];
                if !line.trim_end().is_empty() && pen.width(&format!("{line}{part}")) > max {
                    lines.push(std::mem::take(&mut line).trim_end().to_string());
                }
                line.push_str(part);
                from = to;
            }
        }
        lines.push(line);
    }
    lines
}

/// Size in millimetres that a text element needs at its font size.
pub fn measure_text(
    text: &str,
    style: &TextStyle,
    font_mm: f32,
    wrap_width_mm: Option<f32>,
    fallback: &LabelFont,
) -> (f32, f32) {
    // Measure at 1 px per 0.01 mm for precision, then convert back.
    let ppm = 100.;
    let pen = Pen::new(style, font_mm * ppm, fallback);
    let lines: Vec<Line> = wrap_lines(&pen, text, wrap_width_mm.map(|w| w * ppm)).iter().map(|l| pen.line(l)).collect();
    let room = pen.room(&lines);
    let width = lines.iter().map(|l| l.width).fold(0., f32::max);
    let height = (room.height + room.gap) * (lines.len().max(1) as f32 - 1.) + room.height;
    (wrap_width_mm.unwrap_or(width / ppm), height / ppm)
}

/// Blends a line of glyphs into `layer`, coverage as alpha.
fn draw_line(layer: &mut RgbaImage, pen: &Pen, line: &Line, x: f32, baseline: f32, squeeze: f32) {
    let (w, h) = (layer.width() as i32, layer.height() as i32);
    // Condensing is done by the rasteriser (a narrower horizontal scale), never by moving
    // pixels afterwards, which dropped or doubled columns and notched the stems.
    let fonts: Vec<_> = line.fonts.iter().map(|f| (f, crate::shape::px_scale(f, pen.em_px, pen.stretch * squeeze), pen.embolden(f))).collect();
    for glyph in &line.glyphs {
        let (font, scale, embolden) = fonts[glyph.font];
        // Faux bold: the same glyph again at sub-pixel offsets, keeping the strongest coverage.
        let passes: &[f32] = if embolden > 0. { &[0., 0.5, 1.] } else { &[0.] };
        for step in passes {
            let at = ab_glyph::point(x + glyph.x * squeeze + step * embolden * squeeze, baseline - glyph.y);
            let Some(outlined) = font.outline_glyph(glyph.id.with_scale_and_position(scale, at)) else {
                break;
            };
            let bounds = outlined.px_bounds();
            outlined.draw(|gx, gy, coverage| {
                let px = bounds.min.x as i32 + gx as i32;
                let py = bounds.min.y as i32 + gy as i32;
                if px < 0 || py < 0 || px >= w || py >= h {
                    return;
                }
                let alpha = (coverage.clamp(0., 1.) * 255.) as u8;
                let pixel = layer.get_pixel_mut(px as u32, py as u32);
                if alpha > pixel[3] {
                    *pixel = Rgba([0, 0, 0, alpha]);
                }
            });
        }
    }
}

/// Top and bottom of the ink of a line, relative to its baseline. None for blank text.
fn ink_range(pen: &Pen, line: &Line) -> Option<(f32, f32)> {
    line.glyphs
        .iter()
        .filter_map(|g| {
            let font = &line.fonts[g.font];
            let glyph = g.id.with_scale_and_position(crate::shape::px_scale(font, pen.em_px, pen.stretch), ab_glyph::point(0., 0. - g.y));
            let bounds = font.outline_glyph(glyph)?.px_bounds();
            Some((bounds.min.y, bounds.max.y))
        })
        .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
}

struct TextBox<'a> {
    text: &'a str,
    style: &'a TextStyle,
    em_px: f32,
    width: u32,
    height: u32,
    valign_center: bool,
    /// Highest and lowest ink of all the text this shares a line with (a row of a table), so
    /// that every cell has the same baseline. None: its own.
    line_ink: Option<(f32, f32)>,
}

/// The lines of a text at the size they are drawn. Writing with marks above and below its
/// letters (Hindi, Thai, Arabic) needs more height than the Latin letters a box was made for:
/// a text that shrinks to fit then does so in height as well.
fn set_in_box(style: &TextStyle, text: &str, em_px: f32, width: f32, height: f32, fallback: &LabelFont) -> (Pen, Vec<Line>) {
    let mut pen = Pen::new(style, em_px, fallback);
    let set = |pen: &Pen| -> Vec<Line> { wrap_lines(pen, text, style.wrap.then_some(width)).iter().map(|l| pen.line(l)).collect() };
    let mut lines = set(&pen);
    if !style.fit || !lines.iter().any(|l| l.joined || l.fonts.len() > 1) {
        return (pen, lines);
    }
    // Wrapped lines break elsewhere at another size, so look again after each step.
    for _ in 0..4 {
        let room = pen.room(&lines);
        let ink: Vec<(f32, f32)> = lines.iter().enumerate().filter_map(|(i, l)| ink_range(&pen, l).map(|(a, b)| (a + i as f32 * (room.height + room.gap), b + i as f32 * (room.height + room.gap)))).collect();
        let tall = ink.iter().map(|i| i.1).fold(f32::MIN, f32::max) - ink.iter().map(|i| i.0).fold(f32::MAX, f32::min);
        if ink.is_empty() || tall <= height || pen.em_px < em_px * 0.4 {
            break;
        }
        pen.em_px *= (height / tall).max(0.5) * 0.995;
        lines = set(&pen);
    }
    (pen, lines)
}

/// Whether a text is drawn smaller so that its marks fit the height of its box.
pub fn shrinks_in_height(e: &Element, content: &str, fallback: &LabelFont) -> bool {
    let (width, height) = if matches!(e.rotation % 360, 90 | 270) { (e.height, e.width) } else { (e.width, e.height) };
    const DOTS: f32 = 8.;
    set_in_box(&e.style, content, e.font_mm * DOTS, width * DOTS, height * DOTS, fallback).0.em_px < e.font_mm * DOTS
}

fn draw_text_box(layer: &mut RgbaImage, b: TextBox, fallback: &LabelFont, top: f32) {
    let (pen, lines) = set_in_box(b.style, b.text, b.em_px, b.width as f32, b.height as f32, fallback);
    let room = pen.room(&lines);
    let line_height = room.height + room.gap;
    let block = line_height * (lines.len().max(1) as f32 - 1.) + room.height;
    let top = if b.valign_center {
        ((b.height as f32 - block) / 2.).max(0.)
    } else {
        top
    };
    // A font leaves room for accents above its capitals. In a box as low as the letters
    // that room would push the tails of g, p and y out at the bottom: use it for them.
    let shared = b.line_ink.filter(|_| lines.len() == 1);
    let first = shared.or_else(|| lines.first().and_then(|l| ink_range(&pen, l)));
    let last = shared.or_else(|| lines.last().and_then(|l| ink_range(&pen, l)));
    let top = match (first, last) {
        (Some((ink_top, _)), Some((_, ink_bottom))) => {
            let baseline = top + room.ascent;
            let below = baseline + block - room.height + ink_bottom - b.height as f32;
            let above = baseline + ink_top;
            if below > 0. && below <= above {
                top - below
            } else if shared.is_some() && below > 0. {
                // Not enough room for the whole row: what there is goes to all of it.
                top - above.max(0.)
            } else {
                top
            }
        }
        _ => top,
    };
    for (i, line) in lines.iter().enumerate() {
        let natural = line.width + line.fonts.iter().map(|f| pen.embolden(f)).fold(0., f32::max);
        let squeeze = if b.style.fit && natural > b.width as f32 && natural > 0. {
            b.width as f32 / natural
        } else {
            1.
        };
        let used = natural * squeeze;
        let x = match b.style.align {
            Align::Left => 0.,
            Align::Center => (b.width as f32 - used) / 2.,
            Align::Right => b.width as f32 - used,
        };
        draw_line(layer, &pen, line, x, top + i as f32 * line_height + room.ascent, squeeze);
    }
}

/// Signed coverage of a closed polygon outline/fill, rasterised by distance so strokes
/// of any width stay smooth.
fn draw_polygon(layer: &mut RgbaImage, points: &[(f32, f32)], stroke: f32, fill: bool) {
    let (w, h) = (layer.width(), layer.height());
    let n = points.len();
    if n < 2 {
        return;
    }
    let half = stroke / 2.;
    let (mut minx, mut miny, mut maxx, mut maxy) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for &(x, y) in points {
        minx = minx.min(x);
        miny = miny.min(y);
        maxx = maxx.max(x);
        maxy = maxy.max(y);
    }
    let x0 = (minx - half - 1.).floor().max(0.) as u32;
    let y0 = (miny - half - 1.).floor().max(0.) as u32;
    let x1 = ((maxx + half + 1.).ceil() as u32).min(w);
    let y1 = ((maxy + half + 1.).ceil() as u32).min(h);
    for py in y0..y1 {
        for px in x0..x1 {
            let (cx, cy) = (px as f32 + 0.5, py as f32 + 0.5);
            let mut distance = f32::MAX;
            let mut inside = false;
            for i in 0..n {
                let (ax, ay) = points[i];
                let (bx, by) = points[(i + 1) % n];
                let (dx, dy) = (bx - ax, by - ay);
                let len = dx * dx + dy * dy;
                let t = if len > 0. {
                    (((cx - ax) * dx + (cy - ay) * dy) / len).clamp(0., 1.)
                } else {
                    0.
                };
                let (qx, qy) = (ax + t * dx - cx, ay + t * dy - cy);
                distance = distance.min((qx * qx + qy * qy).sqrt());
                if (ay > cy) != (by > cy) && cx < ax + (cy - ay) / (by - ay) * dx {
                    inside = !inside;
                }
            }
            let stroke_cover = (half + 0.5 - distance).clamp(0., 1.);
            let fill_cover = if fill && inside { 1. } else { 0. };
            let cover = stroke_cover.max(fill_cover);
            if cover > 0. {
                let alpha = (cover * 255.) as u8;
                let pixel = layer.get_pixel_mut(px, py);
                if alpha > pixel[3] {
                    *pixel = Rgba([0, 0, 0, alpha]);
                }
            }
        }
    }
}

/// Draws a border style into the whole layer.
fn draw_border(layer: &mut RgbaImage, style: crate::borders::BorderStyle, stroke: f32) {
    use crate::borders::Mark;
    let (w, h) = (layer.width() as f32, layer.height() as f32);
    for mark in crate::borders::marks(style, w, h, stroke) {
        match mark {
            Mark::Path {
                points,
                closed: true,
                width,
            } => draw_polygon(layer, &points, width, false),
            Mark::Path {
                points,
                closed: false,
                width,
            } => {
                for pair in points.windows(2) {
                    draw_polygon(layer, pair, width, false);
                }
                if points.len() == 1 {
                    draw_polygon(layer, &[points[0], points[0]], width, false);
                }
            }
            Mark::Fill(points) => draw_polygon(layer, &points, 0.8, true),
            Mark::Stripes {
                band,
                period,
                all_sides,
            } => {
                for (x, y, p) in layer.enumerate_pixels_mut() {
                    let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                    let edge = if all_sides {
                        fx.min(fy).min(w - fx).min(h - fy)
                    } else {
                        fy.min(h - fy)
                    };
                    if edge < band && (fx + fy).rem_euclid(period) < period / 2. {
                        *p = BLACK;
                    }
                }
            }
        }
    }
}

fn shape_points(shape: ShapeKind, w: f32, h: f32, inset: f32) -> Vec<(f32, f32)> {
    let (l, t, r, b) = (inset, inset, w - inset, h - inset);
    let (cw, ch) = (r - l, b - t);
    let ellipse = |cx: f32, cy: f32, rx: f32, ry: f32, from: f32, to: f32, steps: usize| {
        (0..=steps).map(move |i| {
            let a = from + (to - from) * i as f32 / steps as f32;
            (cx + rx * a.cos(), cy + ry * a.sin())
        })
    };
    use std::f32::consts::PI;
    match shape {
        ShapeKind::Rectangle | ShapeKind::Border(_) => vec![(l, t), (r, t), (r, b), (l, b)],
        ShapeKind::RoundedRectangle => {
            let radius = cw.min(ch) * 0.2;
            let mut p = Vec::new();
            p.extend(ellipse(
                r - radius,
                t + radius,
                radius,
                radius,
                -PI / 2.,
                0.,
                8,
            ));
            p.extend(ellipse(
                r - radius,
                b - radius,
                radius,
                radius,
                0.,
                PI / 2.,
                8,
            ));
            p.extend(ellipse(
                l + radius,
                b - radius,
                radius,
                radius,
                PI / 2.,
                PI,
                8,
            ));
            p.extend(ellipse(
                l + radius,
                t + radius,
                radius,
                radius,
                PI,
                PI * 1.5,
                8,
            ));
            p
        }
        ShapeKind::Ellipse => ellipse(w / 2., h / 2., cw / 2., ch / 2., 0., 2. * PI, 72)
            .take(72)
            .collect(),
        ShapeKind::Triangle => vec![(l + cw / 2., t), (r, b), (l, b)],
        ShapeKind::Chevron => vec![
            (l, t),
            (l + cw * 0.5, t),
            (r, t + ch / 2.),
            (l + cw * 0.5, b),
            (l, b),
            (l + cw * 0.5, t + ch / 2.),
        ],
        ShapeKind::Arrow => vec![
            (l, t + ch * 0.3),
            (l + cw * 0.6, t + ch * 0.3),
            (l + cw * 0.6, t),
            (r, t + ch / 2.),
            (l + cw * 0.6, b),
            (l + cw * 0.6, t + ch * 0.7),
            (l, t + ch * 0.7),
        ],
    }
}

/// Encodes a linear or 2D barcode as a module matrix (one cell per module).
/// The symbols rxing cannot make, from anyd: GS1 DataBar (one row of modules), MicroPDF417
/// (rows two modules tall) and MaxiCode (its 30 × 33 grid; drawn as hexagons by
/// `maxicode_image`). Quiet zones are left out, as for rxing's codes.
fn anyd_matrix(format: &BarcodeFormat, content: &str) -> Result<rxing::common::BitMatrix, String> {
    use anyd::codes::{databar::DataBarEncoder, maxicode::MaxiCodeEncoder, pdf417::MicroPdf417Encoder};
    use anyd::output::Encoding;
    use anyd::traits::Encode;
    let digits = || content.bytes().filter(|b| !b.is_ascii_whitespace()).collect::<Vec<u8>>();
    let err = |e: anyd::Error| e.to_string();
    let bars = DataBarEncoder::new();
    let encoding = match format {
        BarcodeFormat::DataBar => bars.encode(&bars.build_omni(&digits()).map_err(err)?),
        BarcodeFormat::DataBarLimited => bars.encode(&bars.build_limited(&digits()).map_err(err)?),
        BarcodeFormat::DataBarExpanded => {
            let elements = crate::gs1::parse(content)?;
            let reduced = crate::gs1::encoded(&elements, '\u{1d}');
            bars.encode(&bars.build_expanded(reduced.as_bytes()).map_err(err)?)
        }
        BarcodeFormat::MicroPdf417 => {
            let micro = MicroPdf417Encoder::new();
            micro.encode(&micro.build_text(content).map_err(err)?)
        }
        _ => {
            let maxi = MaxiCodeEncoder::new();
            maxi.encode(&maxi.build_text(content).map_err(err)?)
        }
    }
    .map_err(err)?;
    let mut out;
    match encoding {
        Encoding::Linear(p) => {
            out = rxing::common::BitMatrix::new(p.modules.len() as u32, 1).map_err(|e| e.to_string())?;
            for (x, _) in p.modules.iter().enumerate().filter(|(_, dark)| **dark) {
                out.set(x as u32, 0);
            }
        }
        Encoding::Matrix(m) => {
            out = rxing::common::BitMatrix::new(m.width() as u32, m.height() as u32).map_err(|e| e.to_string())?;
            for y in 0..m.height() {
                for x in (0..m.width()).filter(|x| m.get(*x, y)) {
                    out.set(x as u32, y as u32);
                }
            }
        }
    }
    Ok(out)
}

/// A MaxiCode as printed: hexagonal modules and the bullseye, as large as fits `w` × `h`
/// dots (black where dark), or why it cannot be drawn that small.
fn maxicode_image(content: &str, w: u32, h: u32) -> Result<RgbaImage, String> {
    use anyd::codes::maxicode::{render_hex, MaxiCodeEncoder};
    use anyd::output::Encoding;
    use anyd::traits::Encode;
    let encoder = MaxiCodeEncoder::new();
    let symbol = encoder.build_text(content).map_err(|e| format!("MaxiCode: {e}"))?;
    let Encoding::Matrix(mut grid) = encoder.encode(&symbol).map_err(|e| format!("MaxiCode: {e}"))? else {
        return Err("MaxiCode: no symbol".into());
    };
    // The object is the symbol itself; the label around it is the quiet zone.
    grid.quiet_zone = 0;
    // Scale from a trial render: the symbol's size grows in step with the module pitch.
    let probe = render_hex(&grid, 10.);
    let pitch = 10. * (w as f32 / probe.width() as f32).min(h as f32 / probe.height() as f32);
    if pitch < 3. {
        return Err("MaxiCode needs a larger object at this resolution".into());
    }
    let gray = render_hex(&grid, pitch);
    let mut out = RgbaImage::from_pixel(gray.width() as u32, gray.height() as u32, Rgba([0, 0, 0, 0]));
    for y in 0..gray.height() {
        for x in (0..gray.width()).filter(|x| gray.get(*x, y) < 128) {
            out.put_pixel(x as u32, y as u32, Rgba([0, 0, 0, 255]));
        }
    }
    Ok(out)
}

pub fn barcode_matrix(
    format: &BarcodeFormat,
    content: &str,
) -> Result<rxing::common::BitMatrix, String> {
    let rformat = match format {
        BarcodeFormat::Code128 => RFormat::CODE_128,
        BarcodeFormat::Code39 => RFormat::CODE_39,
        BarcodeFormat::Itf25 | BarcodeFormat::Itf14 => RFormat::ITF,
        BarcodeFormat::Ean13 => RFormat::EAN_13,
        BarcodeFormat::Ean8 => RFormat::EAN_8,
        BarcodeFormat::UpcA => RFormat::UPC_A,
        BarcodeFormat::UpcE => RFormat::UPC_E,
        BarcodeFormat::Codabar => RFormat::CODABAR,
        BarcodeFormat::Code93 => RFormat::CODE_93,
        BarcodeFormat::DataMatrix => RFormat::DATA_MATRIX,
        BarcodeFormat::Pdf417 => RFormat::PDF_417,
        BarcodeFormat::Aztec => RFormat::AZTEC,
        BarcodeFormat::Gs1_128 => RFormat::CODE_128,
        BarcodeFormat::Gs1DataMatrix => RFormat::DATA_MATRIX,
        BarcodeFormat::DataBar
        | BarcodeFormat::DataBarLimited
        | BarcodeFormat::DataBarExpanded
        | BarcodeFormat::MicroPdf417
        | BarcodeFormat::MaxiCode => {
            if content.is_empty() {
                return Err(format!("{} needs a value", format.label()));
            }
            return anyd_matrix(format, content).map_err(|e| format!("{}: {e}", format.label()));
        }
        BarcodeFormat::Code11 | BarcodeFormat::Msi | BarcodeFormat::Plessey => {
            if content.is_empty() {
                return Err(format!("{} needs a value", format.label()));
            }
            let modules = match format {
                BarcodeFormat::Code11 => crate::linear::code11(content),
                BarcodeFormat::Msi => crate::linear::msi(content),
                _ => crate::linear::plessey(content),
            }?;
            let mut out = rxing::common::BitMatrix::new(modules.len() as u32, 1).expect("valid size");
            for (x, dark) in modules.iter().enumerate() {
                if *dark {
                    out.set(x as u32, 0);
                }
            }
            return Ok(out);
        }
    };
    if *format == BarcodeFormat::Itf14
        && (content.len() != 14 || !content.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err("ITF-14 requires exactly 14 digits, including check digit".into());
    }
    if content.is_empty() {
        return Err(format!("{} needs a value", format.label()));
    }
    // The Codabar encoder cannot take anything but plain characters (it would stop the app).
    if *format == BarcodeFormat::Codabar && !content.is_ascii() {
        return Err(wrong_value(format, content));
    }
    let matrix = if format.is_gs1() {
        // GS1: FNC1 first, then the elements with separators where GS1 needs them.
        let elements = crate::gs1::parse(content)?;
        if *format == BarcodeFormat::Gs1_128 {
            let data = format!("\u{f1}{}", crate::gs1::encoded(&elements, '\u{f1}'));
            MultiFormatWriter.encode(&data, &rformat, 0, 0)
        } else {
            let data = crate::gs1::encoded(&elements, '\u{1d}');
            let hints = rxing::EncodeHints { Gs1Format: Some(true), ..Default::default() };
            MultiFormatWriter.encode_with_hints(&data, &rformat, 0, 0, &hints)
        }
    } else {
        MultiFormatWriter.encode(content, &rformat, 0, 0)
    }
    .map_err(|_| wrong_value(format, content))?;
    Ok(trim_quiet_zone(matrix, format.is_2d()))
}

/// The 11 digits of the UPC-A number that a UPC-E of 7 digits stands for: its check digit is
/// worked out from those. None unless it starts with 0 or 1.
fn upc_e_in_full(short: &str) -> Option<String> {
    let system = short.get(..1).filter(|s| matches!(*s, "0" | "1"))?;
    let (d, last) = (short.get(1..6)?, short.get(6..7)?);
    Some(match last {
        "0" | "1" | "2" => format!("{system}{}{last}0000{}", &d[..2], &d[2..]),
        "3" => format!("{system}{}00000{}", &d[..3], &d[3..]),
        "4" => format!("{system}{}00000{}", &d[..4], &d[4..]),
        _ => format!("{system}{d}0000{last}"),
    })
}

/// What is printed under a barcode: its value, with the check digit the bars carry when it
/// was left out.
pub fn printed_value<'a>(format: &BarcodeFormat, content: &'a str) -> std::borrow::Cow<'a, str> {
    let without = match format {
        BarcodeFormat::Ean13 => 12,
        BarcodeFormat::UpcA => 11,
        BarcodeFormat::Ean8 | BarcodeFormat::UpcE => 7,
        BarcodeFormat::DataBar | BarcodeFormat::DataBarLimited => 13,
        _ => return content.into(),
    };
    if content.len() != without || !content.bytes().all(|b| b.is_ascii_digit()) {
        return content.into();
    }
    let digit = if *format == BarcodeFormat::UpcE { upc_e_in_full(content).and_then(|full| crate::gs1::check_digit(&full)) } else { crate::gs1::check_digit(content) };
    digit.map_or(content.into(), |d| format!("{content}{d}").into())
}

/// What is wrong with a value the encoder refused, in words for the person typing it.
fn wrong_value(format: &BarcodeFormat, content: &str) -> String {
    let name = format.label();
    let count = content.chars().count();
    let digits = content.bytes().all(|b| b.is_ascii_digit());
    // Codes of a fixed length, whose last digit is worked out from the others.
    if let Some(full) = match format {
        BarcodeFormat::Ean13 => Some(13),
        BarcodeFormat::UpcA => Some(12),
        BarcodeFormat::Ean8 | BarcodeFormat::UpcE => Some(8),
        _ => None,
    } {
        if !digits {
            return format!("{name} takes digits only");
        }
        if count != full && count != full - 1 {
            return format!("{name} needs {full} digits, or {} and the last one is worked out. This has {count}.", full - 1);
        }
        let start = &content[..full - 1];
        let right = if *format == BarcodeFormat::UpcE { upc_e_in_full(start) } else { Some(start.to_string()) }.and_then(|s| crate::gs1::check_digit(&s));
        return match right {
            Some(d) => format!("{name}: the last digit is a check digit and should be {d}. Correct it, or leave it out."),
            None => format!("{name}: the first digit must be 0 or 1"),
        };
    }
    let foreign = |ok: fn(char) -> bool| content.chars().find(|c| !ok(*c)).map(|c| if c.is_control() { "that character".to_string() } else { format!("“{c}”") });
    match format {
        BarcodeFormat::Itf25 | BarcodeFormat::Itf14 if !digits => format!("{name} takes digits only"),
        BarcodeFormat::Itf25 if count % 2 == 1 => format!("{name} needs an even number of digits. Put a 0 in front."),
        BarcodeFormat::Codabar => format!("{name} takes digits and - $ : / . + only, with a letter A to D at both ends or at neither"),
        _ => match foreign(if format.is_2d() { |c| (c as u32) < 256 } else { |c| c.is_ascii() }) {
            Some(c) if format.is_2d() => format!("{name} cannot hold {c}. A QR code can."),
            Some(c) => format!("{name} cannot hold {c}"),
            None if count > 40 => format!("This is too long for {name} ({count} characters)"),
            None => format!("{name} cannot hold this value"),
        },
    }
}

/// rxing pads 1D symbols with a quiet zone; strip empty margin columns so callers
/// decide the margin and the module count is exact.
fn trim_quiet_zone(matrix: rxing::common::BitMatrix, two_d: bool) -> rxing::common::BitMatrix {
    if two_d {
        return matrix;
    }
    let (w, h) = (matrix.width(), matrix.height());
    let used = |x: u32| (0..h).any(|y| matrix.get(x, y));
    let first = (0..w).find(|&x| used(x));
    let last = (0..w).rev().find(|&x| used(x));
    let (Some(first), Some(last)) = (first, last) else {
        return matrix;
    };
    let mut out = rxing::common::BitMatrix::new(last - first + 1, 1).expect("valid size");
    for x in first..=last {
        if matrix.get(x, h / 2) {
            out.set(x - first, 0);
        }
    }
    out
}

/// Width in modules of a linear barcode, used to size imported objects.
pub fn barcode_modules(format: &BarcodeFormat, content: &str) -> Option<u32> {
    barcode_matrix(format, content).ok().map(|m| m.width())
}

pub fn qr_code(e: &Element, content: &str) -> Result<QrCode, String> {
    let ec = match e.qr_ecc {
        QrEcc::L => EcLevel::L,
        QrEcc::M => EcLevel::M,
        QrEcc::Q => EcLevel::Q,
        QrEcc::H => EcLevel::H,
    };
    if e.qr_version == 0 {
        QrCode::with_error_correction_level(content.as_bytes(), ec)
    } else {
        QrCode::with_version(content.as_bytes(), Version::Normal(e.qr_version as i16), ec)
    }
    .map_err(|v| format!("QR: {v}"))
}

fn load_image(e: &Element, content: &str) -> Result<image::DynamicImage, String> {
    if let Some(bytes) = e.embedded_image(content) {
        return image::load_from_memory(bytes).map_err(|v| format!("Embedded image: {v}"));
    }
    image::open(content).map_err(|v| format!("Cannot open image {content}: {v}"))
}

#[cfg(test)]
pub fn render(
    p: &Project,
    c: Calibration,
    dpi: f32,
    font: &LabelFont,
    calibration: bool,
) -> Result<RgbaImage, String> {
    render_row(p, c, dpi, font, calibration, 0)
}
pub fn render_row(
    p: &Project,
    c: Calibration,
    dpi: f32,
    font: &LabelFont,
    calibration: bool,
    row: usize,
) -> Result<RgbaImage, String> {
    render_row_mode(p, c, dpi, font, calibration, row, None)
}
pub fn render_preview_row(
    p: &Project,
    c: Calibration,
    dpi: f32,
    font: &LabelFont,
    calibration: bool,
    row: usize,
) -> Result<RgbaImage, String> {
    let mut problems = Vec::new();
    let image = render_row_mode(p, c, dpi, font, calibration, row, Some(&mut problems))?;
    match problems.into_iter().next() {
        Some((_, why)) => Err(why),
        None => Ok(image),
    }
}

/// The label for an editor: what can be drawn is, and the objects that cannot come back with
/// the reason, by their place in the label. A record with a bad value never leaves the picture
/// of another record standing.
pub fn render_preview(p: &Project, dpi: f32, font: &LabelFont, row: usize) -> Result<(RgbaImage, Vec<(usize, String)>), String> {
    let mut problems = Vec::new();
    let image = render_row_mode(p, Calibration::default(), dpi, font, false, row, Some(&mut problems))?;
    Ok((image, problems))
}

/// Alignment sheet: millimetre rulers along the top and left edges with numbers every
/// 10 mm, so one print shows exactly which part of the label width the printer covers.
fn render_calibration_sheet(
    p: &Project,
    out: &mut RgbaImage,
    pos: impl Fn(f32, f32) -> (i32, i32),
    px: impl Fn(f32) -> i32,
    scale: f32,
    font: &LabelFont,
    dpi: f32,
) {
    let mut x = 0.;
    while x <= p.width {
        let (a, b) = pos(x, 1.);
        let (_, end) = pos(x, if (x as i32) % 10 == 0 { 4. } else { 2.5 });
        imageproc::drawing::draw_line_segment_mut(
            out,
            (a as f32, b as f32),
            (a as f32, end as f32),
            BLACK,
        );
        x += 1.;
    }
    let mut y = 0.;
    while y <= p.height {
        let (a, b) = pos(1., y);
        let (end, _) = pos(if (y as i32) % 10 == 0 { 4. } else { 2.5 }, y);
        imageproc::drawing::draw_line_segment_mut(
            out,
            (a as f32, b as f32),
            (end as f32, b as f32),
            BLACK,
        );
        y += 1.;
    }
    let pen = Pen::new(&TextStyle::default(), (2.4 * dpi / 25.4 * scale).max(6.), font);
    let ascent = pen.room(&[]).ascent;
    // draw_line paints onto transparent layers, so compose the numbers separately.
    let mut layer = RgbaImage::new(out.width(), out.height());
    let mut mark = 10;
    while mark as f32 <= p.width - 2. {
        let label = pen.line(&mark.to_string());
        let (cx, top) = pos(mark as f32, 4.6);
        draw_line(&mut layer, &pen, &label, cx as f32 - label.width / 2., top as f32 + ascent, 1.);
        mark += 10;
    }
    image::imageops::overlay(out, &layer, 0, 0);
    if p.height >= 25. {
        let (x, y) = pos(5., 5.);
        let rw = px((p.width - 10.).max(1.) * scale).max(1) as u32;
        let rh = px((p.height - 10.).max(1.) * scale).max(1) as u32;
        draw_hollow_rect_mut(out, Rect::at(x, y).of_size(rw, rh), BLACK);
    }
}

fn render_row_mode(
    p: &Project,
    c: Calibration,
    dpi: f32,
    font: &LabelFont,
    calibration: bool,
    row: usize,
    mut preview: Option<&mut Vec<(usize, String)>>,
) -> Result<RgbaImage, String> {
    p.validate()?;
    if ![c.x, c.y, c.scale, dpi].iter().all(|v| v.is_finite())
        || !(50.0..=150.).contains(&c.scale)
        || !(72.0..=600.).contains(&dpi)
    {
        return Err("Invalid calibration or resolution".into());
    }
    let w = mm_pixels(p.width, dpi) as u32;
    let h = mm_pixels(p.height, dpi) as u32;
    if u64::from(w) * u64::from(h) > 24_000_000 {
        return Err("Page exceeds 24 megapixels. Reduce resolution or paper size.".into());
    }
    let mut out = RgbaImage::from_pixel(w, h, Rgba([255, 255, 255, 255]));
    let scale = c.scale / 100.;
    let px = |v: f32| mm_pixels(v, dpi);
    let pos = |x: f32, y: f32| (px(x * scale + c.x), px(y * scale + c.y));
    if calibration {
        render_calibration_sheet(p, &mut out, pos, px, scale, font, dpi);
        return Ok(out);
    }
    for (i, e) in p.elements.iter().enumerate() {
        if !e.visible || (preview.is_none() && !e.printable) {
            continue;
        }
        match (element_bitmap(p, e, row, dpi, c, font), &mut preview) {
            (Ok(Some(bitmap)), _) => image::imageops::overlay(&mut out, &bitmap.image, bitmap.x, bitmap.y),
            (Ok(None), _) => {}
            (Err(why), Some(problems)) => problems.push((i, why)),
            (Err(why), None) => return Err(on_record(p, e, row, why)),
        }
    }
    for pixel in out.pixels_mut() {
        pixel[3] = 255;
    }
    Ok(out)
}

/// One element drawn on its own transparent bitmap, positioned in page pixels.
pub struct ElementBitmap {
    pub image: RgbaImage,
    pub x: i64,
    pub y: i64,
}

/// Resolves an element's content for a data page; `None` when the page has no record
/// for the element's section.
pub fn resolved_content(p: &Project, e: &Element, row: usize) -> Result<Option<String>, String> {
    let data_row = data_row_for_element(p, row, e);
    if let Some(data) = &p.data {
        if data_row >= data.count() {
            return Ok(None);
        }
        return data.resolve(&e.content, data_row).map(Some);
    }
    // Past the end of a numbered series the place stays empty, like a sheet's last row.
    if p.series_end().is_some_and(|end| data_row >= end) {
        return Ok(None);
    }
    if e.content.contains("{{") {
        return crate::data::resolve_template(&e.content, None, data_row).map(Some);
    }
    Ok(Some(e.content.clone()))
}

/// Renders one element (with rotation and any text overhang) at `dpi` and calibration `c`.
/// The editor caches these per element; page output composites them in stacking order.
pub fn element_bitmap(
    p: &Project,
    e: &Element,
    row: usize,
    dpi: f32,
    c: Calibration,
    font: &LabelFont,
) -> Result<Option<ElementBitmap>, String> {
    let Some(content) =
        resolved_content(p, e, row).map_err(|err| format!("{}: {err}", display_name(e)))?
    else {
        return Ok(None);
    };
    let scale = c.scale / 100.;
    let mut bitmap = draw_element(e, &content, dpi * scale, font)?;
    bitmap.x += mm_pixels(e.x * scale + c.x, dpi) as i64;
    bitmap.y += mm_pixels(e.y * scale + c.y, dpi) as i64;
    Ok(Some(bitmap))
}

/// `why` with the record it is about, as the person counts them, so it can be found in the
/// sheet. A label without data or a series has nothing to name.
fn on_record(p: &Project, e: &Element, page: usize, why: String) -> String {
    match record_name(p, data_row_for_element(p, page, e)) {
        Some(name) => format!("{name}: {why}"),
        None => why,
    }
}

/// "Record 12" for a row of the data, "Label 12" in a numbered series.
pub fn record_name(p: &Project, row: usize) -> Option<String> {
    match &p.data {
        // Ticked rows, or rows with their copies, are a sheet of their own.
        Some(data) => (data.count() > 1 || !data.source_rows.is_empty()).then(|| format!("Record {}", data.source_rows.get(row).copied().unwrap_or(row) + 1)),
        None => (p.records() > 1).then(|| format!("Label {}", row + 1)),
    }
}

pub fn display_name(e: &Element) -> String {
    if e.name.is_empty() {
        e.kind.label().to_string()
    } else {
        e.name.clone()
    }
}

/// Draws an element with already-resolved content. The bitmap's `x`/`y` are relative to
/// the element's top-left corner (negative when text extends past the left edge).
pub fn draw_element(
    e: &Element,
    content: &str,
    dpi: f32,
    font: &LabelFont,
) -> Result<ElementBitmap, String> {
    let px = |v: f32| mm_pixels(v, dpi);
    let rotation = e.rotation % 360;
    let (render_width, render_height) = if matches!(rotation, 90 | 270) {
        (e.height, e.width)
    } else {
        (e.width, e.height)
    };
    let ew = px(render_width).max(1) as u32;
    let eh = px(render_height).max(1) as u32;
    if u64::from(ew) * u64::from(eh) > 24_000_000 {
        return Err(format!(
            "{}: object is too large to render",
            display_name(e)
        ));
    }
    let (mut layer, overflow) = render_element(e, content, ew, eh, dpi, font)
        .map_err(|err| format!("{}: {err}", display_name(e)))?;
    let mut ox = 0i64;
    if let Some((text, dx, dy)) = overflow {
        if rotation == 0 && (dx < 0 || dy + text.height() as i64 > eh as i64) {
            // Grow the bitmap to hold text that extends past the symbol.
            let left = (-dx).max(0);
            let w = (ew as i64 + 2 * left) as u32;
            let h = (dy + text.height() as i64).max(eh as i64) as u32;
            let mut grown = RgbaImage::from_pixel(w, h, Rgba([0, 0, 0, 0]));
            image::imageops::overlay(&mut grown, &layer, left, 0);
            image::imageops::overlay(&mut grown, &text, left + dx, dy);
            layer = grown;
            ox = -left;
        } else {
            image::imageops::overlay(&mut layer, &text, dx, dy);
        }
    }
    let layer = match rotation {
        90 => image::imageops::rotate90(&layer),
        180 => image::imageops::rotate180(&layer),
        270 => image::imageops::rotate270(&layer),
        _ => layer,
    };
    Ok(ElementBitmap {
        image: layer,
        x: ox,
        y: 0,
    })
}

/// Space between a code and its human-readable line, as BarTender lays it out.
pub const HR_GAP_MM: f32 = 0.9;
/// Height reserved for a human-readable line at an em size.
pub fn hr_text_height(font_mm: f32) -> f32 {
    font_mm * 1.25
}
/// Nearest whole printer dots per module. A few percent of overhang is accepted so a
/// nominal X-dimension survives (0.25 mm is 2.95 dots at 300 dpi: print 3, not 2).
fn dots_per_module(space: u32, modules: u32) -> u32 {
    let exact = space as f32 / modules.max(1) as f32;
    if exact.round() * modules as f32 <= space as f32 * 1.06 {
        exact.round() as u32
    } else {
        exact.floor() as u32
    }
}

/// Merges positioned parts (offsets relative to the object) into one bitmap.
fn compose(parts: Vec<(RgbaImage, i64, i64)>) -> (RgbaImage, i64, i64) {
    let left = parts.iter().map(|p| p.1).min().unwrap_or(0);
    let top = parts.iter().map(|p| p.2).min().unwrap_or(0);
    let right = parts
        .iter()
        .map(|p| p.1 + p.0.width() as i64)
        .max()
        .unwrap_or(1);
    let bottom = parts
        .iter()
        .map(|p| p.2 + p.0.height() as i64)
        .max()
        .unwrap_or(1);
    let mut out = RgbaImage::from_pixel(
        (right - left).max(1) as u32,
        (bottom - top).max(1) as u32,
        Rgba([0, 0, 0, 0]),
    );
    for (image, x, y) in parts {
        image::imageops::overlay(&mut out, &image, x - left, y - top);
    }
    (out, left, top)
}

/// Human-readable line under a code, laid out on its own layer so it may extend past
/// the symbol's width (centred), as label software prints it.
fn hr_layer(
    e: &Element,
    content: &str,
    ew: u32,
    text_h: u32,
    em_px: f32,
    font: &LabelFont,
) -> (RgbaImage, i64) {
    let style = TextStyle {
        align: Align::Center,
        fit: false,
        wrap: false,
        ..e.style.clone()
    };
    let natural = Pen::new(&style, em_px, font).width(content).ceil() as u32 + 4;
    let width = natural.max(ew);
    let mut layer = RgbaImage::from_pixel(width, text_h, Rgba([0, 0, 0, 0]));
    draw_text_box(
        &mut layer,
        TextBox {
            text: content,
            style: &style,
            em_px,
            width,
            height: text_h,
            valign_center: true,
            line_ink: None,
        },
        font,
        0.,
    );
    (layer, -((width - ew) as i64 / 2))
}

/// Draws one element, unrotated, into a transparent `ew × eh` layer.
/// `dpi` is the effective resolution (already including calibration scale).
fn render_element(
    e: &Element,
    content: &str,
    ew: u32,
    eh: u32,
    dpi: f32,
    font: &LabelFont,
) -> Result<(RgbaImage, Option<(RgbaImage, i64, i64)>), String> {
    let mut layer = RgbaImage::from_pixel(ew, eh, Rgba([0, 0, 0, 0]));
    let mut overflow = None;
    let mm = |v: f32| v * dpi / 25.4;
    match e.kind {
        Kind::Text | Kind::Time => {
            let text = if e.kind == Kind::Time {
                crate::clock::now().format(content).to_string()
            } else {
                content.to_string()
            };
            // Inverse text keeps a little room between the letters and the box edge.
            let pad = if e.style.inverse {
                (mm(e.font_mm) * 0.25).round() as u32
            } else {
                0
            };
            let (tw, th) = (ew.saturating_sub(2 * pad).max(1), eh);
            let top = match e.style.valign {
                crate::model::VAlign::Top => 0.,
                valign => {
                    let (_, block) = measure_text(
                        &text,
                        &e.style,
                        e.font_mm,
                        e.style.wrap.then_some(tw as f32 * 25.4 / dpi),
                        font,
                    );
                    let free = (eh as f32 - mm(block)).max(0.);
                    if valign == crate::model::VAlign::Middle {
                        free / 2.
                    } else {
                        free
                    }
                }
            };
            let mut words = RgbaImage::from_pixel(tw, th, Rgba([0, 0, 0, 0]));
            draw_text_box(
                &mut words,
                TextBox {
                    text: &text,
                    style: &e.style,
                    em_px: mm(e.font_mm),
                    width: tw,
                    height: th,
                    valign_center: false,
                    line_ink: None,
                },
                font,
                top,
            );
            if e.style.inverse {
                // An opaque black box with the letters cut out in white.
                for p in layer.pixels_mut() {
                    *p = Rgba([0, 0, 0, 255]);
                }
                for (x, y, p) in words.enumerate_pixels() {
                    if p[3] > 0 {
                        layer.put_pixel(x + pad, y, Rgba([p[3], p[3], p[3], 255]));
                    }
                }
            } else {
                layer = words;
            }
        }
        Kind::Rectangle if matches!(e.shape, ShapeKind::Border(_)) => {
            let ShapeKind::Border(style) = e.shape else {
                unreachable!()
            };
            draw_border(&mut layer, style, mm(e.stroke_mm).max(1.));
        }
        Kind::Rectangle => {
            let stroke = mm(e.stroke_mm).max(1.);
            let points = shape_points(e.shape, ew as f32, eh as f32, stroke / 2.);
            draw_polygon(&mut layer, &points, stroke, e.fill);
        }
        Kind::Line => {
            let stroke = mm(e.stroke_mm).max(1.);
            let (a, b) = if ew >= eh {
                ((0., eh as f32 / 2.), (ew as f32, eh as f32 / 2.))
            } else {
                ((ew as f32 / 2., 0.), (ew as f32 / 2., eh as f32))
            };
            // A degenerate polygon of two points draws a stroked segment.
            draw_polygon(&mut layer, &[a, b], stroke, false);
        }
        Kind::Image | Kind::Logo => {
            let img = load_image(e, content)?;
            let mut fit = img
                .resize(ew, eh, image::imageops::FilterType::Lanczos3)
                .to_rgba8();
            // Black and white at print resolution, so the preview is what prints.
            e.image_look.apply(&mut fit);
            image::imageops::overlay(
                &mut layer,
                &fit,
                ((ew - fit.width()) / 2) as i64,
                ((eh - fit.height()) / 2) as i64,
            );
        }
        Kind::Qr => {
            let qr = qr_code(e, content)?;
            let margin = e.qr_margin as u32;
            let modules = qr.width() as u32 + 2 * margin;
            let (gap, text_h) = if e.human_readable {
                (
                    mm(HR_GAP_MM).round() as u32,
                    mm(hr_text_height(e.font_mm)).ceil() as u32,
                )
            } else {
                (0, 0)
            };
            let side = ew.min(eh.saturating_sub(text_h + gap));
            let dot = dots_per_module(side, modules);
            if dot < 1 {
                return Err("QR is too small for this resolution".into());
            }
            let side_px = modules * dot;
            // The symbol and its text stay together, centred in the box: whole-dot
            // modules can leave the symbol smaller than the space for it, and that
            // spare room must not open up between the code and its text.
            // The white quiet zone under the symbol already counts towards the gap.
            let gap = gap.saturating_sub(margin * dot);
            let block = side_px + if text_h > 0 { gap + text_h } else { 0 };
            let oy = eh.saturating_sub(block) / 2;
            // Quiet zone stays opaque so artwork beneath cannot corrupt the symbol.
            let mut symbol = RgbaImage::from_pixel(side_px, side_px, Rgba([255, 255, 255, 255]));
            for my in 0..qr.width() {
                for mx in 0..qr.width() {
                    if qr[(mx, my)] == Color::Dark {
                        fill_rect(
                            &mut symbol,
                            (mx as u32 + margin) * dot,
                            (my as u32 + margin) * dot,
                            dot,
                            dot,
                        );
                    }
                }
            }
            let mut parts = vec![(symbol, (ew as i64 - side_px as i64) / 2, oy as i64)];
            if text_h > 0 {
                let (text, dx) = hr_layer(e, content, ew, text_h, mm(e.font_mm), font);
                parts.push((text, dx, (oy + side_px + gap) as i64));
            }
            overflow = Some(compose(parts));
        }
        Kind::Barcode if e.barcode_format == BarcodeFormat::MaxiCode => {
            let symbol = maxicode_image(content, ew, eh)?;
            let (sw, sh) = symbol.dimensions();
            overflow = Some(compose(vec![(symbol, (ew as i64 - sw as i64) / 2, (eh as i64 - sh as i64) / 2)]));
        }
        Kind::Barcode => {
            let matrix = barcode_matrix(&e.barcode_format, content)?;
            let two_d = e.barcode_format.is_2d();
            let (gap, text_h) = if e.human_readable && !two_d {
                (
                    mm(HR_GAP_MM).round() as u32,
                    mm(hr_text_height(e.font_mm)).ceil() as u32,
                )
            } else {
                (0, 0)
            };
            let bar_h = eh.saturating_sub(text_h + gap);
            if two_d {
                let dot = (ew / matrix.width()).min(eh / matrix.height());
                if dot < 1 {
                    return Err(format!(
                        "{} needs a larger object at this resolution",
                        e.barcode_format.label()
                    ));
                }
                let ox = (ew - matrix.width() * dot) / 2;
                let oy = (eh - matrix.height() * dot) / 2;
                for yy in 0..matrix.height() {
                    for xx in 0..matrix.width() {
                        if matrix.get(xx, yy) {
                            fill_rect(&mut layer, ox + xx * dot, oy + yy * dot, dot, dot);
                        }
                    }
                }
            } else {
                // Whole printer dots per module keep every bar the same width on thermal heads.
                let module = dots_per_module(ew, matrix.width());
                if module < 1 || bar_h < 1 {
                    return Err(format!(
                        "{} needs a wider object at this resolution ({} modules)",
                        e.barcode_format.label(),
                        matrix.width()
                    ));
                }
                // Bars are centred on the object and may overhang it slightly (see
                // `dots_per_module`); they go on their own bitmap so no bar is clipped.
                let total = matrix.width() * module;
                let mut bars = RgbaImage::from_pixel(total, bar_h, Rgba([0, 0, 0, 0]));
                for xx in 0..matrix.width() {
                    if matrix.get(xx, 0) {
                        fill_rect(&mut bars, xx * module, 0, module, bar_h);
                    }
                }
                let mut parts = vec![(bars, (ew as i64 - total as i64) / 2, 0)];
                if text_h > 0 {
                    let (text, dx) = hr_layer(e, &printed_value(&e.barcode_format, content), ew, text_h, mm(e.font_mm), font);
                    parts.push((text, dx, (bar_h + gap) as i64));
                }
                overflow = Some(compose(parts));
            }
        }
        Kind::Table => {
            let rows: Vec<Vec<&str>> = content
                .lines()
                .take(40)
                .map(|line| line.split('\t').take(20).collect())
                .collect();
            let row_count = rows.len().max(1);
            let col_count = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
            let stroke = mm(e.stroke_mm).max(1.);
            let (fw, fh) = (ew as f32, eh as f32);
            let cell_w = fw / col_count as f32;
            let cell_h = fh / row_count as f32;
            let inset = stroke / 2.;
            draw_polygon(
                &mut layer,
                &shape_points(ShapeKind::Rectangle, fw, fh, inset),
                stroke,
                false,
            );
            for column in 1..col_count {
                let xx = column as f32 * cell_w;
                draw_polygon(&mut layer, &[(xx, 0.), (xx, fh)], stroke, false);
            }
            for row_index in 1..row_count {
                let yy = row_index as f32 * cell_h;
                draw_polygon(&mut layer, &[(0., yy), (fw, yy)], stroke, false);
            }
            let padding = mm(0.5);
            let em = mm(e.font_mm).min(cell_h * 0.8);
            let pen = Pen::new(&e.style, em, font);
            for (row_index, cells) in rows.iter().enumerate() {
                let line_ink = cells
                    .iter()
                    .filter(|c| !e.style.wrap || wrap_lines(&pen, c, Some((cell_w - 2. * padding).max(1.) as u32 as f32)).len() == 1)
                    .filter_map(|c| ink_range(&pen, &pen.line(c)))
                    .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
                for (column, cell) in cells.iter().enumerate() {
                    if cell.is_empty() {
                        continue;
                    }
                    let cw = (cell_w - 2. * padding).max(1.) as u32;
                    let ch = (cell_h - 2. * padding).max(1.) as u32;
                    let mut clipped = RgbaImage::from_pixel(cw, ch, Rgba([0, 0, 0, 0]));
                    draw_text_box(
                        &mut clipped,
                        TextBox {
                            text: cell,
                            style: &e.style,
                            em_px: em,
                            width: cw,
                            height: ch,
                            valign_center: true,
                            line_ink,
                        },
                        font,
                        0.,
                    );
                    image::imageops::overlay(
                        &mut layer,
                        &clipped,
                        (column as f32 * cell_w + padding) as i64,
                        (row_index as f32 * cell_h + padding) as i64,
                    );
                }
            }
        }
        Kind::ArcText => {
            let words: String = content.chars().take(80).collect();
            let pen = Pen::new(&TextStyle { width_scale: 1., ..e.style.clone() }, mm(e.font_mm).max(1.), font);
            let line = pen.line(&words);
            // The letters, each with its marks: glyphs that belong together turn together.
            let mut letters: Vec<Line> = Vec::new();
            let mut cluster = None;
            for glyph in &line.glyphs {
                if cluster != Some(glyph.cluster) {
                    letters.push(Line { fonts: line.fonts.clone(), glyphs: Vec::new(), width: 0., joined: true });
                    cluster = Some(glyph.cluster);
                }
                if let Some(letter) = letters.last_mut() {
                    letter.width += glyph.advance;
                    letter.glyphs.push(*glyph);
                }
            }
            if !letters.is_empty() {
                let sweep = e.arc_degrees.to_radians();
                let half = sweep / 2.;
                let font_px = pen.em_px;
                let radius = ((ew as f32 - font_px) / 2. / half.sin())
                    .min((eh as f32 - font_px) / (1. - half.cos()).max(0.1))
                    .max(1.);
                let patch_size = (font_px * 2.5).ceil().max(8.) as u32;
                let room = pen.room(&letters);
                let count = letters.len() as f32;
                // Joined writing keeps its own distances, as far as the arc is long enough.
                let along = (line.width / (radius * sweep)).max(1.);
                let mut before = -line.width / 2.;
                for (index, letter) in letters.iter().enumerate() {
                    let fraction = (index as f32 + 0.5) / count;
                    let middle = before + letter.width / 2.;
                    before += letter.width;
                    let angle = if line.joined { middle / radius / along } else { -half + fraction * sweep };
                    let cx = ew as f32 / 2. + radius * angle.sin();
                    let cy = eh as f32 - font_px - radius * (angle.cos() - half.cos());
                    let mut glyph =
                        RgbaImage::from_pixel(patch_size, patch_size, Rgba([0, 0, 0, 0]));
                    let start = letter.glyphs.iter().map(|g| g.x).fold(f32::MAX, f32::min);
                    draw_line(
                        &mut glyph,
                        &pen,
                        letter,
                        (patch_size as f32 - letter.width) / 2. - start,
                        (patch_size as f32 - room.height) / 2. + room.ascent,
                        1.,
                    );
                    let rotated = rotate_about_center(
                        &glyph,
                        angle,
                        Interpolation::Bilinear,
                        Rgba([0, 0, 0, 0]),
                    );
                    image::imageops::overlay(
                        &mut layer,
                        &rotated,
                        (cx - patch_size as f32 / 2.) as i64,
                        (cy - patch_size as f32 / 2.) as i64,
                    );
                }
            }
        }
    }
    Ok((layer, overflow))
}

fn fill_rect(layer: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32) {
    for yy in y..(y + h).min(layer.height()) {
        for xx in x..(x + w).min(layer.width()) {
            layer.put_pixel(xx, yy, BLACK);
        }
    }
}

/// Whether every page can print, before the first one goes out: its fields have values, and
/// its codes and pictures can be drawn at this resolution. Texts always can.
pub fn check_rows(p: &Project, c: Calibration, dpi: f32, font: &LabelFont, pages: &[usize]) -> Result<(), String> {
    match first_bad(p, c, dpi, font, pages) {
        Some(bad) => Err(on_record(p, &p.elements[bad.element], bad.page, bad.why)),
        None => Ok(()),
    }
}

/// The first page of a run that cannot print, the object it stops at, and why.
#[derive(Clone, Debug, PartialEq)]
pub struct Bad {
    pub element: usize,
    pub page: usize,
    pub why: String,
}

/// The first of `pages` with an object that cannot be drawn.
pub fn first_bad(p: &Project, c: Calibration, dpi: f32, font: &LabelFont, pages: &[usize]) -> Option<Bad> {
    let check = |e: &Element, page: usize| -> Result<(), String> {
        if matches!(e.kind, Kind::Text | Kind::Time) {
            return resolved_content(p, e, page).map(|_| ()).map_err(|why| format!("{}: {why}", display_name(e)));
        }
        element_bitmap(p, e, page, dpi, c, font).map(|_| ())
    };
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 16);
    let at = crate::clock::now();
    let mut first: Option<(usize, Bad)> = None;
    for (element, e) in p.elements.iter().enumerate().filter(|(_, e)| e.visible && e.printable) {
        // The same on every label: once is enough. Nothing after a page already found counts.
        let until = first.as_ref().map_or(pages.len(), |(n, _)| *n);
        let rows = if e.content.contains("{{") { &pages[..until] } else { &pages[..until.min(1)] };
        let found = std::thread::scope(|scope| {
            let parts: Vec<_> = rows
                .chunks(rows.len().div_ceil(threads).max(1))
                .enumerate()
                .map(|(n, part)| {
                    scope.spawn(move || {
                        let _clock = crate::clock::stop_at(at);
                        part.iter().enumerate().find_map(|(i, page)| check(e, *page).err().map(|why| (n, i, *page, why)))
                    })
                })
                .collect();
            let results: Vec<_> = parts.into_iter().map(|h| h.join().unwrap_or_else(|_| Some((0, 0, rows[0], "Checking the labels failed".into())))).collect();
            results.into_iter().flatten().next()
        });
        if let Some((n, i, page, why)) = found {
            first = Some((n * rows.len().div_ceil(threads).max(1) + i, Bad { element, page, why }));
        }
    }
    first.map(|(_, bad)| bad)
}

/// Renders many pages using every CPU core; results keep page order.
pub fn render_pages(
    p: &Project,
    c: Calibration,
    dpi: f32,
    font: &LabelFont,
    calibration: bool,
    pages: &[usize],
    progress: &(dyn Fn(usize) + Sync),
) -> Result<Vec<RgbaImage>, String> {
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .clamp(1, 16);
    let chunk = pages.len().div_ceil(threads).max(1);
    let done = std::sync::atomic::AtomicUsize::new(0);
    let at = crate::clock::now();
    let results: Vec<Result<Vec<RgbaImage>, String>> = std::thread::scope(|scope| {
        let handles: Vec<_> = pages
            .chunks(chunk)
            .map(|part| {
                let done = &done;
                scope.spawn(move || {
                    let _clock = crate::clock::stop_at(at);
                    part.iter()
                        .map(|page| {
                            let image = render_row(p, c, dpi, font, calibration, *page);
                            progress(done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1);
                            image
                        })
                        .collect()
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| {
                h.join()
                    .unwrap_or_else(|_| Err("Render thread failed".into()))
            })
            .collect()
    });
    let mut out = Vec::with_capacity(pages.len());
    for part in results {
        out.extend(part?);
    }
    Ok(out)
}

pub fn data_row_for_element(project: &Project, page: usize, element: &Element) -> usize {
    let cell = project.grid.cell_at(
        project.width,
        project.height,
        element.x + element.width / 2.,
        element.y + element.height / 2.,
    );
    page * project.grid.count() + cell
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever is typed, the app keeps running and says what is wrong in plain words.
    #[test]
    fn a_wrong_barcode_value_is_explained() {
        let why = |f: BarcodeFormat, v: &str| barcode_matrix(&f, v).unwrap_err();
        assert_eq!(why(BarcodeFormat::Ean13, "4006381333932"), "EAN-13: the last digit is a check digit and should be 1. Correct it, or leave it out.");
        assert_eq!(why(BarcodeFormat::UpcA, "036000291453"), "UPC-A: the last digit is a check digit and should be 2. Correct it, or leave it out.");
        assert_eq!(why(BarcodeFormat::Ean13, "12345"), "EAN-13 needs 13 digits, or 12 and the last one is worked out. This has 5.");
        assert_eq!(why(BarcodeFormat::UpcA, "4006381333931"), "UPC-A needs 12 digits, or 11 and the last one is worked out. This has 13.");
        assert_eq!(why(BarcodeFormat::Ean8, "ABC"), "EAN-8 takes digits only");
        assert_eq!(why(BarcodeFormat::UpcE, "51234565"), "UPC-E: the first digit must be 0 or 1");
        assert_eq!(why(BarcodeFormat::Itf25, "123"), "ITF-25 needs an even number of digits. Put a 0 in front.");
        assert_eq!(why(BarcodeFormat::Code128, "Caf\u{e9}"), "Code 128 cannot hold \u{201c}\u{e9}\u{201d}");
        assert_eq!(why(BarcodeFormat::DataMatrix, "\u{65e5}\u{672c}"), "Data Matrix cannot hold \u{201c}\u{65e5}\u{201d}. A QR code can.");
        assert!(why(BarcodeFormat::Codabar, "A\u{e9}B").starts_with("Codabar takes digits and"), "it used to stop the app");
        // The digit it names is right: with it, the code is accepted. Every last digit of UPC-E,
        // which decides how the number is written in full.
        let numbers = (0..10).map(|n| (BarcodeFormat::UpcE, format!("012345{n}"))).chain([(BarcodeFormat::UpcE, "1987653".into()), (BarcodeFormat::Ean8, "7351353".into()), (BarcodeFormat::Ean13, "590123412345".into())]);
        for (f, start) in numbers {
            let good: Vec<_> = (0..10).filter(|d| barcode_matrix(&f, &format!("{start}{d}")).is_ok()).collect();
            assert_eq!(good.len(), 1, "{start}");
            let wrong = why(f, &format!("{start}{}", (good[0] + 1) % 10));
            assert!(wrong.contains(&format!("should be {}.", good[0])), "{start}: {wrong}");
        }
        let long = "7".repeat(83);
        for f in BarcodeFormat::ALL {
            for v in ["1", "12", "A12", "a", "ABC", "-", "$ /", "A1B", "\u{e9}", "A\u{e9}A", "\u{65e5}\u{672c}", "\u{1f600}", "\t", "\u{0}", "0123456", "51234565", "5123456", "(01)1", &long] {
                if let Err(e) = barcode_matrix(f, v) {
                    assert!(!e.contains("Exception") && !e.contains("null") && e.contains(f.label()) || f.is_gs1(), "{f:?} {v:?}: {e}");
                    assert!(!e.contains("Exception"), "{f:?} {v:?}: {e}");
                }
            }
        }
    }

    /// Marks above and below the letters stay whole in a box made for Latin letters.
    #[test]
    #[cfg_attr(not(windows), ignore = "needs the fonts Windows installs")]
    fn tall_writing_shrinks_into_a_low_box() {
        let font = load_font().unwrap();
        let ink = |height: f32, font_mm: f32| {
            let mut e = Element::new(Kind::Text, "शुद्ध ग्राम ट्ठु", 0., 0., 60., height);
            e.font_mm = font_mm;
            let image = draw_element(&e, &e.content, 300., &font).unwrap().image;
            let rows: Vec<u32> = image.enumerate_rows().filter(|(_, row)| row.clone().any(|(_, _, p)| p[3] > 100)).map(|(y, _)| y).collect();
            rows.len() as i32
        };
        let (small, _) = set_in_box(&TextStyle::default(), "शुद्ध ग्राम ट्ठु", 100., 5000., 80., &font);
        assert!(small.em_px < 100.);
        // As tall in the low box as with room at that size: nothing is cut.
        let whole = ink(12., 5. * small.em_px / 100.);
        assert!((ink(4., 5.) - whole).abs() <= 2 && whole < ink(12., 5.), "{} {whole}", ink(4., 5.));
        let latin = Element { font_mm: 5., ..Element::new(Kind::Text, "Typing", 0., 0., 60., 4.) };
        assert!(!shrinks_in_height(&latin, &latin.content, &font), "Latin text keeps its size");
    }

    /// Every writing system on one sheet, to look at (bench/out/scripts.png).
    #[test]
    #[ignore = "makes a picture to look at"]
    fn picture_of_writing_systems() {
        let words = ["हिन्दी: शुद्ध घी, क्षत्रिय, र्कि", "தமிழ்: கோதுமை மாவு", "বাংলা: খাঁটি মধু", "తెలుగు: స్వచ్ఛమైన", "ಕನ್ನಡ: ಸಕ್ಕರೆ", "മലയാളം: പഞ്ചസാര", "ગુજરાતી: ખાંડ", "ਪੰਜਾਬੀ: ਖੰਡ", "العربية: عسل طبيعي 500 g", "עברית: דבש (טהור) 12", "ไทย: น้ำผึ้งแท้", "中文：纯天然蜂蜜", "日本語：はちみつ", "한국어: 꿀", "Ελληνικά, Русский, café €₹→", "Emoji 🙂🍯 ✓"];
        let mut p = Project { width: 150., height: 100., elements: Vec::new(), ..Default::default() };
        for (i, w) in words.iter().enumerate() {
            let mut e = Element::new(Kind::Text, *w, 3. + (i % 2) as f32 * 74., 2. + (i / 2) as f32 * 9., 70., 8.);
            e.font_mm = 5.;
            e.style.bold = i % 4 == 3;
            p.elements.push(e);
        }
        let mut arc = Element::new(Kind::ArcText, "शुद्ध शहद عسل", 5., 74., 60., 24.);
        arc.font_mm = 5.;
        let mut wrapped = Element::new(Kind::Text, "原材料名：純小麦粉、砂糖、食塩、植物油脂、膨張剤 น้ำตาลทรายขาวบริสุทธิ์ शुद्ध गेहूं का आटा", 75., 74., 72., 25.);
        wrapped.font_mm = 4.;
        wrapped.style.wrap = true;
        p.elements.extend([arc, wrapped]);
        let image = render_row(&p, Calibration::default(), 203., &load_font().unwrap(), false, 0).unwrap();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("bench/out");
        std::fs::create_dir_all(&dir).unwrap();
        image.save(dir.join("scripts.png")).unwrap();
    }

    #[test]
    fn the_number_under_a_code_has_the_check_digit_of_its_bars() {
        let shown = |f, v| printed_value(&f, v).into_owned();
        assert_eq!(shown(BarcodeFormat::Ean13, "400638133393"), "4006381333931");
        assert_eq!(shown(BarcodeFormat::Ean13, "4006381333931"), "4006381333931");
        assert_eq!(shown(BarcodeFormat::UpcA, "03600029145"), "036000291452");
        assert_eq!(shown(BarcodeFormat::DataBar, "0950110153000"), "09501101530003");
        assert_eq!(shown(BarcodeFormat::Code128, "400638133393"), "400638133393");
        // The bars take the same digit, whether it is typed or not.
        for (f, v) in [(BarcodeFormat::Ean13, "590123412345"), (BarcodeFormat::Ean8, "7351353"), (BarcodeFormat::UpcA, "03600029145"), (BarcodeFormat::UpcE, "0123456"), (BarcodeFormat::DataBar, "0950110153000"), (BarcodeFormat::DataBarLimited, "1501234567890")] {
            let full = shown(f.clone(), v);
            assert_eq!(full.len(), v.len() + 1, "{f:?}");
            let bars = |v: &str| { let m = barcode_matrix(&f, v).unwrap(); (0..m.width()).map(|x| m.get(x, 0)).collect::<Vec<_>>() };
            assert_eq!(bars(v), bars(&full), "{f:?}");
        }
    }

    fn sheet(rows: &[&str]) -> Project {
        let mut p = Project { width: 60., height: 30., ..Default::default() };
        let mut e = Element::new(Kind::Barcode, "{{Code}}", 8., 5., 44., 18.);
        e.barcode_format = BarcodeFormat::Ean13;
        p.elements = vec![Element::new(Kind::Text, "{{Code}}", 2., 24., 40., 5.), e];
        p.data = Some(std::sync::Arc::new(crate::data::DataSource {
            source_rows: vec![],
            exact: Vec::new(),
            name: "s".into(),
            sheet: String::new(),
            headers: vec!["Code".into()],
            rows: rows.iter().map(|r| vec![r.to_string()]).collect(),
        }));
        p
    }

    /// One bad row among many is named as the person counts it, and the first of them.
    #[test]
    fn a_bad_record_is_named() {
        let font = load_font().unwrap();
        let mut rows = vec!["4006381333931"; 40];
        (rows[17], rows[30]) = ("400638", "x");
        let mut p = sheet(&rows);
        let pages: Vec<usize> = (0..40).collect();
        let c = Calibration::default();
        let bad = first_bad(&p, c, 203., &font, &pages).unwrap();
        assert_eq!((bad.element, bad.page), (1, 17));
        for why in [check_rows(&p, c, 203., &font, &pages).unwrap_err(), render_pages(&p, c, 203., &font, false, &pages, &|_| {}).unwrap_err()] {
            assert!(why.starts_with("Record 18: Barcode: EAN-13 needs 13 digits"), "{why}");
        }
        // Ticked rows keep the number they have in the sheet.
        std::sync::Arc::make_mut(p.data.as_mut().unwrap()).source_rows = (100..140).collect();
        assert!(check_rows(&p, c, 203., &font, &pages).unwrap_err().starts_with("Record 118: "));
        // Two across: the second label of the first row.
        let mut p = sheet(&["4006381333931", "nope"]);
        p.width = 120.;
        p.grid.columns = 2;
        p.elements[1].x += 60.;
        assert!(render_row(&p, c, 203., &font, false, 0).unwrap_err().starts_with("Record 2: "));
        // The editor shows the rest of such a label, and says what it left out.
        let (picture, problems) = render_preview(&p, 203., &font, 0).unwrap();
        assert!(problems.len() == 1 && problems[0].0 == 1 && picture.pixels().any(|p| p[0] < 100));
        // A label without data has nothing to name.
        let mut one = sheet(&["1"]);
        one.data = None;
        one.elements = vec![Element { barcode_format: BarcodeFormat::Ean13, ..Element::new(Kind::Barcode, "12", 2., 2., 40., 15.) }];
        assert!(render_row(&one, c, 203., &font, false, 0).unwrap_err().starts_with("Barcode: "));
    }

    /// "Item" and "Qty" in one row stand on one line, also where the tail of the "y" hardly fits.
    #[test]
    fn cells_of_a_table_row_share_a_baseline() {
        let font = load_font().unwrap();
        let bottom_of_first = |text: &str, height: f32| {
            let mut p = Project { width: 40., height: 10., ..Default::default() };
            let mut e = Element::new(Kind::Table, text, 0., 0., 40., height);
            e.font_mm = 3.;
            e.stroke_mm = 0.1;
            p.elements = vec![e];
            let img = render(&p, Calibration::default(), 600., &font, false).unwrap();
            // The lowest ink of the first cell, clear of the lines around it.
            let (w, h) = (img.width() / 2 - 12, (height / 25.4 * 600.) as u32 - 8);
            (8..h).rev().find(|y| (8..w).any(|x| img.get_pixel(x, *y)[0] < 128)).unwrap()
        };
        for height in [3.4, 3.6, 3.8, 4., 4.2, 4.6, 5., 8.] {
            // Same letters first: alone they are where they were, next to tails they go along.
            let (tails, both) = (bottom_of_first("nnn\tnnn", height), bottom_of_first("nnn\tgypj", height));
            let second = bottom_of_first("nnngypj\tnnn", height);
            assert!(both <= tails, "{height}");
            assert!(second > both, "{height}: tails hang below the line");
        }
        // The same word in both cells, one of them with a tail: one baseline.
        let ink = |text: &str| {
            let mut p = Project { width: 40., height: 3.6, ..Default::default() };
            let mut e = Element::new(Kind::Table, text, 0., 0., 40., 3.6);
            e.font_mm = 3.;
            e.stroke_mm = 0.1;
            p.elements = vec![e];
            let img = render(&p, Calibration::default(), 600., &font, false).unwrap();
            let half = img.width() / 2;
            let top = |from: u32, to: u32| (6..img.height()).find(|y| (from..to).any(|x| img.get_pixel(x, *y)[0] < 128)).unwrap();
            (top(8, half - 12), top(half + 8, img.width() - 12))
        };
        let (left, right) = ink("Hn\tHy");
        assert_eq!(left, right);
    }
    fn element(kind: Kind, content: &str, x: f32, y: f32, w: f32, h: f32) -> Element {
        Element::new(kind, content, x, y, w, h)
    }
    #[test]
    fn hidden_and_nonprinting_objects_have_distinct_output_rules() {
        let mut project = Project::default();
        project.elements[0].kind = Kind::Rectangle;
        project.elements[0].printable = false;
        let font = load_font().unwrap();
        let printed = render_row(&project, Calibration::default(), 203., &font, false, 0).unwrap();
        let preview =
            render_preview_row(&project, Calibration::default(), 203., &font, false, 0).unwrap();
        assert!(printed.pixels().all(|p| p[0] == 255));
        assert!(preview.pixels().any(|p| p[0] == 0));
        project.elements[0].visible = false;
        assert!(
            render_preview_row(&project, Calibration::default(), 203., &font, false, 0)
                .unwrap()
                .pixels()
                .all(|p| p[0] == 255)
        );
    }
    fn png_bytes(color: [u8; 4], w: u32, h: u32) -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        RgbaImage::from_pixel(w, h, Rgba(color))
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        bytes.into_inner()
    }
    fn embedded(kind: Kind, color: [u8; 4], x: f32, y: f32, w: f32, h: f32) -> Element {
        let mut e = element(kind, "embedded.png", x, y, w, h);
        e.image = Some(EmbeddedImage {
            source: e.content.clone(),
            bytes: png_bytes(color, 8, 8),
        });
        e
    }
    #[test]
    fn element_order_controls_printed_stacking() {
        let font = load_font().unwrap();
        let mut p = Project::default();
        let red = embedded(Kind::Image, [255, 0, 0, 255], 0., 0., 15., 15.);
        let blue = embedded(Kind::Image, [0, 0, 255, 255], 0., 0., 15., 15.);
        p.elements = vec![red, blue];
        let first = render(&p, Calibration::default(), 300., &font, false).unwrap();
        assert_eq!(first.get_pixel(80, 80).0, [0, 0, 255, 255]);
        p.elements.swap(0, 1);
        let second = render(&p, Calibration::default(), 300., &font, false).unwrap();
        assert_eq!(second.get_pixel(80, 80).0, [255, 0, 0, 255]);
    }
    #[test]
    fn text_antialiasing_preserves_opaque_content_beneath_it() {
        let font = load_font().unwrap();
        let mut p = Project::default();
        p.width = 40.;
        p.height = 20.;
        let mut base = embedded(Kind::Image, [0, 0, 0, 255], 0., 0., 40., 20.);
        base.image.as_mut().unwrap().bytes = png_bytes([0, 0, 0, 255], 40, 20);
        let mut label = element(Kind::Text, "A", 0., 0., 40., 20.);
        label.font_mm = 8.;
        p.elements = vec![base, label];
        let rendered = render(&p, Calibration::default(), 300., &font, false).unwrap();
        assert!(rendered.pixels().all(|pixel| pixel.0 == [0, 0, 0, 255]));
    }
    #[test]
    fn calibrated_raster_and_codes() {
        let font = load_font().unwrap();
        let mut p = Project::default();
        p.elements = vec![element(Kind::Qr, "TEST", 1., 1., 12., 12.)];
        let img = render(&p, Calibration::default(), 300., &font, false).unwrap();
        assert_eq!(img.dimensions(), (591, 177));
        assert!(img.pixels().any(|p| p[0] == 0));
        let shifted = render(
            &p,
            Calibration {
                x: 2.,
                ..Default::default()
            },
            300.,
            &font,
            false,
        )
        .unwrap();
        assert_ne!(img, shifted);
    }
    #[test]
    fn excessive_raster_rejected() {
        let font = load_font().unwrap();
        let p = Project {
            width: 1000.,
            height: 1000.,
            ..Default::default()
        };
        assert!(render(&p, Calibration::default(), 600., &font, false).is_err());
    }
    #[test]
    fn embedded_image_and_logo_render_without_original_files() {
        let font = load_font().unwrap();
        for kind in [Kind::Image, Kind::Logo] {
            let mut project = Project::default();
            project.elements = vec![embedded(kind, [10, 100, 220, 255], 2., 2., 10., 10.)];
            let image = render(&project, Calibration::default(), 300., &font, false).unwrap();
            assert!(image
                .pixels()
                .any(|p| p[0] == 10 && p[1] == 100 && p[2] == 220));
        }
    }
    #[test]
    fn all_menu_barcode_formats_render() {
        let font = load_font().unwrap();
        for (format, value) in [
            (BarcodeFormat::Code128, "ABC123"),
            (BarcodeFormat::Code39, "ABC123"),
            (BarcodeFormat::Itf25, "123456"),
            (BarcodeFormat::Ean13, "5901234123457"),
            (BarcodeFormat::Ean8, "96385074"),
            (BarcodeFormat::UpcA, "036000291452"),
            (BarcodeFormat::UpcE, "04252614"),
            (BarcodeFormat::Codabar, "A1234B"),
            (BarcodeFormat::Itf14, "10012345000017"),
            (BarcodeFormat::Code93, "ABC123"),
            (BarcodeFormat::DataMatrix, "ABC123"),
            (BarcodeFormat::Pdf417, "ABC123"),
            (BarcodeFormat::Aztec, "ABC123"),
        ] {
            let mut e = element(Kind::Barcode, value, 2., 2., 96., 21.);
            e.barcode_format = format.clone();
            e.human_readable = true;
            let p = Project {
                width: 100.,
                height: 25.,
                elements: vec![e],
                ..Default::default()
            };
            let img = render(&p, Calibration::default(), 300., &font, false)
                .unwrap_or_else(|e| panic!("{}: {e}", format.label()));
            assert!(img.pixels().any(|px| px[0] == 0), "{}", format.label());
        }
    }
    #[test]
    fn qr_text_sits_right_under_the_symbol() {
        let font = load_font().unwrap();
        // Tall box (sized by width, spare height) and wide box (whole-dot modules leave
        // the symbol smaller than its room).
        for (w, h) in [(11., 20.), (30., 12.)] {
            let mut e = element(Kind::Qr, "LMX1P0926-101203", 0., 0., w, h);
            e.human_readable = true;
            e.font_mm = 1.6;
            let p = Project {
                width: w,
                height: h,
                elements: vec![e],
                ..Default::default()
            };
            let img = render(&p, Calibration::default(), 203., &font, false).unwrap();
            let inked: Vec<u32> = (0..img.height())
                .filter(|&y| (0..img.width()).any(|x| img.get_pixel(x, y)[0] < 128))
                .collect();
            // The widest run of blank rows is the code-to-text gap: the symbol's quiet
            // zone (4 modules, about 1.5 mm here) and a little of the text's line spacing.
            let widest = inked.windows(2).map(|w| w[1] - w[0] - 1).max().unwrap();
            assert!(
                widest as f32 <= 2.3 * 203. / 25.4,
                "{w}×{h}: {widest} blank rows between QR and text"
            );
            // The pair is centred: similar space above and below.
            let (top, bottom) = (inked[0], img.height() - 1 - inked[inked.len() - 1]);
            assert!(
                top.abs_diff(bottom) <= 14,
                "{w}×{h}: top {top}, bottom {bottom}"
            );
        }
    }
    #[test]
    fn linear_bars_use_whole_dots_per_module() {
        let font = load_font().unwrap();
        let e = element(Kind::Barcode, "ABC123", 0., 0., 40., 10.);
        let modules = barcode_modules(&e.barcode_format, &e.content).unwrap();
        let p = Project {
            width: 40.,
            height: 10.,
            elements: vec![e],
            ..Default::default()
        };
        let img = render(&p, Calibration::default(), 203., &font, false).unwrap();
        // Count run lengths along the middle row: all must be multiples of the module.
        let module = img.width() / modules;
        let row: Vec<bool> = (0..img.width())
            .map(|x| img.get_pixel(x, 20)[0] < 128)
            .collect();
        let mut run = 1;
        for pair in row.windows(2) {
            if pair[0] == pair[1] {
                run += 1;
            } else {
                if pair[0] {
                    assert_eq!(run % module, 0, "bar width {run} not multiple of {module}");
                }
                run = 1;
            }
        }
    }
    #[test]
    fn table_time_arc_text_and_shapes_render() {
        let font = load_font().unwrap();
        for (kind, content, shape) in [
            (Kind::Table, "Item\tQty\nWidget\t2", ShapeKind::Rectangle),
            (Kind::Time, "%Y-%m-%d", ShapeKind::Rectangle),
            (Kind::ArcText, "CURVED", ShapeKind::Rectangle),
            (Kind::Rectangle, "", ShapeKind::Chevron),
            (Kind::Rectangle, "", ShapeKind::Ellipse),
            (Kind::Line, "", ShapeKind::Rectangle),
        ] {
            let mut project = Project::default();
            project.width = 60.;
            project.height = 30.;
            let mut e = element(kind, content, 3., 3., 54., 25.);
            e.shape = shape;
            project.elements = vec![e];
            let image = render(&project, Calibration::default(), 300., &font, false).unwrap();
            assert!(image.pixels().any(|pixel| pixel[0] < 100));
        }
    }
    #[test]
    fn text_alignment_and_measurement() {
        let font = load_font().unwrap();
        let style = TextStyle::default();
        let (w, h) = measure_text("Hello", &style, 3., None, &font);
        assert!(w > 5. && w < 15., "width {w}");
        assert!(h > 2.5 && h < 4.5, "height {h}");
        let (_, wrapped) = measure_text("Hello there world", &style, 3., Some(10.), &font);
        assert!(wrapped > h * 2., "wrapped height {wrapped}");
        let mut p = Project::default();
        p.width = 40.;
        p.height = 10.;
        let mut e = element(Kind::Text, "X", 0., 0., 40., 10.);
        e.style.align = Align::Right;
        p.elements = vec![e];
        let img = render(&p, Calibration::default(), 203., &font, false).unwrap();
        let first_dark =
            (0..img.width()).find(|&x| (0..img.height()).any(|y| img.get_pixel(x, y)[0] < 128));
        assert!(first_dark.unwrap() > img.width() * 3 / 4);
    }
    #[test]
    fn every_symbology_scans_at_thermal_resolutions() {
        use rxing::BarcodeFormat as R;
        let font = load_font().unwrap();
        let cases = [
            (BarcodeFormat::Code128, "LMX1PYW-42", R::CODE_128),
            (BarcodeFormat::Code39, "ABC-123", R::CODE_39),
            (BarcodeFormat::Itf25, "12345678", R::ITF),
            (BarcodeFormat::Ean13, "5901234123457", R::EAN_13),
            (BarcodeFormat::Ean8, "96385074", R::EAN_8),
            (BarcodeFormat::UpcA, "036000291452", R::UPC_A),
            (BarcodeFormat::UpcE, "04252614", R::UPC_E),
            (BarcodeFormat::Codabar, "A1234B", R::CODABAR),
            (BarcodeFormat::Itf14, "10012345000017", R::ITF),
            (BarcodeFormat::Code93, "ABC123", R::CODE_93),
            (BarcodeFormat::DataMatrix, "LMB0125-1000702", R::DATA_MATRIX),
            (BarcodeFormat::Pdf417, "LMB0125-1000702", R::PDF_417),
            (BarcodeFormat::Aztec, "LMB0125-1000702", R::AZTEC),
            (BarcodeFormat::Gs1_128, "(01)09501101530003(17)261231(10)AB12", R::CODE_128),
            (BarcodeFormat::Gs1DataMatrix, "(01)09501101530003(10)AB12(21)7", R::DATA_MATRIX),
            (BarcodeFormat::DataBar, "09501101530003", R::RSS_14),
            (BarcodeFormat::DataBarExpanded, "(01)09501101530003(3103)000150", R::RSS_EXPANDED),
        ];
        for dpi in [203., 300.] {
            for (format, value, expected) in &cases {
                // Symbols sit well inside the label so every format has its quiet zone.
                let mut e = element(Kind::Barcode, value, 15., 4., 40., 17.);
                e.barcode_format = format.clone();
                e.human_readable = !format.is_2d();
                let p = Project {
                    width: 70.,
                    height: 25.,
                    elements: vec![e],
                    ..Default::default()
                };
                let img = render(&p, Calibration::default(), dpi, &font, false).unwrap();
                let luma: Vec<u8> = img.pixels().map(|p| p[0]).collect();
                let decoded = rxing::helpers::detect_in_luma(
                    luma,
                    img.width(),
                    img.height(),
                    Some(*expected),
                )
                .unwrap_or_else(|err| {
                    panic!("{} at {dpi} dpi did not scan: {err}", format.label())
                });
                // GS1 readers return the elements with or without brackets, separators as GS.
                let text = decoded.getText().replace(['\u{1d}', '(', ')'], "");
                let gs1 = value.replace(['(', ')'], "");
                // Codabar readers drop the A-D start/stop guards.
                let value = if *format == BarcodeFormat::Codabar {
                    value.trim_matches(|c| "ABCD".contains(c))
                } else if format.is_gs1() {
                    gs1.as_str()
                } else {
                    value
                };
                // UPC/EAN readers may report the normalised GTIN form.
                assert!(
                    text.ends_with(value.trim_start_matches('0')) || text == value,
                    "{}: {text} != {value}",
                    format.label()
                );
            }
            for ecc in QrEcc::ALL {
                let mut e = element(
                    Kind::Qr,
                    "https://www.lumevo.in/claim-warranty?code=LMB0125-1000702",
                    2.,
                    2.,
                    20.,
                    20.,
                );
                e.qr_ecc = ecc.clone();
                let p = Project {
                    width: 24.,
                    height: 24.,
                    elements: vec![e],
                    ..Default::default()
                };
                let img = render(&p, Calibration::default(), dpi, &font, false).unwrap();
                let luma: Vec<u8> = img.pixels().map(|p| p[0]).collect();
                let decoded = rxing::helpers::detect_in_luma(
                    luma,
                    img.width(),
                    img.height(),
                    Some(R::QR_CODE),
                )
                .unwrap_or_else(|err| panic!("QR {} at {dpi} dpi: {err}", ecc.label()));
                assert!(decoded.getText().ends_with("LMB0125-1000702"));
            }
        }
    }
    /// MaxiCode is drawn as hexagons around a bullseye; rxing reads it from the bare symbol.
    #[test]
    fn maxicode_and_micropdf417_render() {
        use rxing::{BarcodeFormat as R, DecodeHints};
        let font = load_font().unwrap();
        let mut e = element(Kind::Barcode, "LL Studio 1Z999AA10123456784", 0., 0., 28.14, 26.91);
        e.barcode_format = BarcodeFormat::MaxiCode;
        let p = Project { width: 28.14, height: 26.91, elements: vec![e], ..Default::default() };
        let img = render(&p, Calibration::default(), 300., &font, false).unwrap();
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("bench/out");
        let _ = std::fs::create_dir_all(&dir);
        let _ = img.save(dir.join("maxicode.png"));
        let luma: Vec<u8> = img.pixels().map(|p| p[0]).collect();
        let hints = DecodeHints { PureBarcode: Some(true), ..Default::default() };
        let decoded = rxing::helpers::detect_in_luma_with_hints(luma, img.width(), img.height(), Some(R::MAXICODE), &mut hints.clone())
            .expect("MaxiCode did not scan");
        assert!(decoded.getText().contains("LL Studio 1Z999AA10123456784"), "{}", decoded.getText());

        // MicroPDF417: rows two modules tall, a few columns wide.
        let m = barcode_matrix(&BarcodeFormat::MicroPdf417, "LMB0125-1000702").unwrap();
        assert!(m.width() >= 38 && m.height() >= 22 && m.height() % 2 == 0, "{}x{}", m.width(), m.height());
        assert!(barcode_matrix(&BarcodeFormat::DataBarLimited, "15012345678907").is_ok());
        assert!(barcode_matrix(&BarcodeFormat::DataBarLimited, "25012345678903").is_err());
    }
    #[test]
    fn alignment_sheet_has_numbered_ruler() {
        let font = load_font().unwrap();
        let p = Project {
            width: 110.,
            height: 15.,
            elements: vec![],
            ..Default::default()
        };
        let img = render_row(&p, Calibration::default(), 203., &font, true, 0).unwrap();
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("bench/out");
        let _ = std::fs::create_dir_all(&dir);
        let _ = img.save(dir.join("alignment-110x15.png"));
        // Ink appears across the whole width, including near the right edge.
        let right = (img.width() - 40..img.width())
            .any(|x| (0..img.height()).any(|y| img.get_pixel(x, y)[0] < 128));
        assert!(right);
    }
    #[test]
    fn every_border_style_draws_ink_inside_its_box() {
        let font = load_font().unwrap();
        let styles = crate::borders::BorderStyle::ALL;
        let cols = 6;
        let (cw, ch) = (50., 30.);
        let rows = styles.len().div_ceil(cols);
        let mut p = Project {
            width: cw * cols as f32,
            height: ch * rows as f32,
            elements: vec![],
            ..Default::default()
        };
        for (i, &style) in styles.iter().enumerate() {
            let (x, y) = ((i % cols) as f32 * cw, (i / cols) as f32 * ch);
            let mut e = Element::new(Kind::Rectangle, "", x + 2., y + 2., cw - 4., ch - 4.);
            e.shape = ShapeKind::Border(style);
            e.stroke_mm = style.stroke_mm();
            p.elements.push(e);
            let mut label = Element::new(Kind::Text, style.name(), x + 8., y + 12., cw - 16., 5.);
            label.font_mm = 2.5;
            label.style.align = Align::Center;
            p.elements.push(label);
        }
        let img = render_row(&p, Calibration::default(), 203., &font, false, 0).unwrap();
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("bench/out");
        let _ = std::fs::create_dir_all(&dir);
        let _ = img.save(dir.join("borders.png"));
        let dots = 203. / 25.4;
        for i in 0..styles.len() {
            let (x0, y0) = (
                ((i % cols) as f32 * cw + 2.) * dots,
                ((i / cols) as f32 * ch + 2.) * dots,
            );
            // Ink near the left edge of each box: the border is drawn.
            let ink = (y0 as u32..(y0 + (ch - 4.) * dots) as u32).any(|y| {
                (x0 as u32..(x0 + 3. * dots) as u32).any(|x| img.get_pixel(x, y)[0] < 128)
            });
            assert!(ink, "{}", styles[i].name());
        }
    }
    #[test]
    fn multi_up_fields_advance_per_section() {
        let mut project = Project::default();
        project.grid.columns = 3;
        project.grid.gap_x = 1.;
        let cell = project.grid.cell(project.width, project.height, 0);
        let mut e = project.elements[0].clone();
        e.width = cell.width;
        e.height = cell.height;
        for index in 0..3 {
            e.x = project.grid.cell(project.width, project.height, index).x;
            assert_eq!(data_row_for_element(&project, 2, &e), 6 + index);
        }
    }
}

/// Saves a rendered label as PNG, or JPG (by the path's extension) laid on white.
pub fn save_picture(page: &RgbaImage, path: &std::path::Path) -> Result<(), String> {
    let jpg = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg"));
    let result = if jpg {
        // JPG has no transparency: lay the label on white.
        let mut rgb = image::RgbImage::new(page.width(), page.height());
        for (x, y, p) in page.enumerate_pixels() {
            let a = p[3] as u32;
            let mix = |c: u8| ((c as u32 * a + 255 * (255 - a)) / 255) as u8;
            rgb.put_pixel(x, y, image::Rgb([mix(p[0]), mix(p[1]), mix(p[2])]));
        }
        std::fs::File::create(path)
            .map_err(image::ImageError::IoError)
            .and_then(|f| {
                let mut out = std::io::BufWriter::new(f);
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92).encode_image(&rgb)
            })
    } else {
        page.save_with_format(path, image::ImageFormat::Png)
    };
    result.map_err(|e| format!("Could not save {}: {e}", path.display()))
}
