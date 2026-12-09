//! Opens ZPL (Zebra) label files, `.zpl` and `.prn`, as editable labels.
//!
//! Read: the label size (`^PW`, `^LL`), home (`^LH`), field positions (`^FO`, `^FT`), text
//! (`^A`, `^CF`, `^FB`, `^FW`, `^FH` hex escapes), barcodes (`^BY` and `^BC ^B3 ^BA ^BE ^B8
//! ^BU ^B9 ^B2 ^BK ^BQ ^BX ^B7 ^BO/^B0`), boxes, lines and circles (`^GB ^GC ^GE ^GD`),
//! graphics (`^GF` in ASCII hex, compressed hex and Base64/Z64), serial numbers (`^SN`, `^SF`)
//! and variable fields (`^FN`, which become data columns "Field 1", "Field 2"…). Commands
//! that only set up the printer are skipped and listed. The first label of a file opens;
//! files with several labels say how many there were.
use crate::model::{Align, BarcodeFormat, EmbeddedImage, Element, Kind, Project, ShapeKind};
use std::collections::BTreeSet;

/// What the import made, and what it left out.
pub struct Imported {
    pub project: Project,
    pub skipped: BTreeSet<String>,
    pub labels: usize,
}

#[derive(Clone, Copy)]
struct Font {
    height: f32,
    width: f32,
    rotation: u16,
}

#[derive(Default)]
struct Field {
    x: f32,
    y: f32,
    /// ^FT places the baseline (bottom left), ^FO the top left.
    baseline: bool,
    font: Option<Font>,
    block: Option<(f32, u32, Align)>,
    hex: Option<char>,
    barcode: Option<(BarcodeFormat, f32, bool)>,
    qr_mag: Option<f32>,
    serial: Option<String>,
    variable: Option<u32>,
    reverse: bool,
}

/// Splits ZPL into commands: (two-letter name, parameters). `^A` keeps its font letter in the
/// parameters ("^A0N,30,30" gives ("A", "0N,30,30")); `~` commands are named with their tilde.
fn commands(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut chars = text.char_indices().peekable();
    let mut starts = Vec::new();
    while let Some((i, c)) = chars.next() {
        if c == '^' || c == '~' {
            starts.push(i);
        }
    }
    for (n, &s) in starts.iter().enumerate() {
        let end = starts.get(n + 1).copied().unwrap_or(text.len());
        let cmd = &text[s..end];
        let body: String = cmd.chars().skip(1).collect();
        let prefix = &cmd[..1];
        let mut it = body.chars();
        let a = it.next().unwrap_or(' ').to_ascii_uppercase();
        if a == 'A' && prefix == "^" {
            out.push(("A".into(), body[1..].trim_end_matches(['\r', '\n']).to_string()));
            continue;
        }
        let b = it.next().unwrap_or(' ').to_ascii_uppercase();
        let name = if prefix == "~" { format!("~{a}{b}") } else { format!("{a}{b}") };
        let params = body.chars().skip(2).collect::<String>();
        // Field data keeps its spaces and line breaks; other parameters lose trailing breaks.
        let params = if name == "FD" || name == "FV" { params } else { params.trim_end_matches(['\r', '\n']).to_string() };
        out.push((name, params));
    }
    out
}

fn num(params: &str, i: usize) -> Option<f32> {
    params.split(',').nth(i).and_then(|v| v.trim().parse::<f32>().ok())
}

fn part(params: &str, i: usize) -> &str {
    params.split(',').nth(i).map(str::trim).unwrap_or("")
}

fn rotation(c: &str) -> Option<u16> {
    match c.chars().next().map(|c| c.to_ascii_uppercase()) {
        Some('N') => Some(0),
        Some('R') => Some(90),
        Some('I') => Some(180),
        Some('B') => Some(270),
        _ => None,
    }
}

/// `^FH` escapes: the indicator (default `_`) and two hex digits make one byte.
fn unhex(data: &str, indicator: char) -> String {
    let mut bytes = Vec::new();
    let mut it = data.chars().peekable();
    while let Some(c) = it.next() {
        if c == indicator {
            let h: String = it.by_ref().take(2).collect();
            if let Ok(b) = u8::from_str_radix(&h, 16) {
                bytes.push(b);
                continue;
            }
            bytes.extend(c.to_string().as_bytes());
            bytes.extend(h.as_bytes());
        } else {
            let mut buf = [0u8; 4];
            bytes.extend(c.encode_utf8(&mut buf).as_bytes());
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// `^GF` data to 1-bit rows: ASCII hex (with ZPL's run-length compression) or :B64:/:Z64:.
fn graphic_rows(data: &str, row_bytes: usize, total: usize) -> Option<Vec<u8>> {
    let data = data.trim();
    if let Some(rest) = data.strip_prefix(":B64:").or_else(|| data.strip_prefix(":Z64:")) {
        use base64::Engine;
        let payload = rest.split(':').next().unwrap_or("");
        let raw = base64::engine::general_purpose::STANDARD.decode(payload).ok()?;
        let bytes = if data.starts_with(":Z64:") {
            use std::io::Read;
            let mut out = Vec::new();
            flate2::read::ZlibDecoder::new(raw.as_slice()).read_to_end(&mut out).ok()?;
            out
        } else {
            raw
        };
        return Some(bytes);
    }
    // Compressed hex: G..Y repeat 1..19, g..z repeat 20..400; ',' fills the row with 0,
    // '!' with 1, ':' repeats the previous row.
    let mut out: Vec<u8> = Vec::with_capacity(total);
    let mut row: Vec<u8> = Vec::new();
    let mut nibbles: Vec<u8> = Vec::new();
    let mut count = 0usize;
    let flush_nibbles = |nibbles: &mut Vec<u8>, row: &mut Vec<u8>| {
        while nibbles.len() >= 2 {
            row.push(nibbles[0] << 4 | nibbles[1]);
            nibbles.drain(..2);
        }
    };
    let mut prev: Vec<u8> = vec![0; row_bytes];
    let end_row = |row: &mut Vec<u8>, out: &mut Vec<u8>, prev: &mut Vec<u8>, fill: u8| {
        row.resize(row_bytes, fill);
        out.extend_from_slice(row);
        *prev = std::mem::take(row);
    };
    for c in data.chars() {
        match c {
            'G'..='Y' => count += (c as usize - 'G' as usize) + 1,
            'g'..='z' => count += ((c as usize - 'g' as usize) + 1) * 20,
            '0'..='9' | 'A'..='F' | 'a'..='f' => {
                let v = c.to_digit(16)? as u8;
                for _ in 0..count.max(1) {
                    nibbles.push(v);
                }
                count = 0;
                flush_nibbles(&mut nibbles, &mut row);
                if row.len() >= row_bytes {
                    let rest = row.split_off(row_bytes);
                    end_row(&mut row, &mut out, &mut prev, 0);
                    row = rest;
                }
            }
            ',' => end_row(&mut row, &mut out, &mut prev, 0),
            '!' => end_row(&mut row, &mut out, &mut prev, 0xFF),
            ':' => {
                let copy = prev.clone();
                out.extend_from_slice(&copy);
            }
            _ => {}
        }
    }
    if !row.is_empty() {
        end_row(&mut row, &mut out, &mut prev, 0);
    }
    out.truncate(total);
    Some(out)
}

fn graphic_png(bits: &[u8], row_bytes: usize) -> Option<(Vec<u8>, u32, u32)> {
    if row_bytes == 0 {
        return None;
    }
    let h = (bits.len() / row_bytes) as u32;
    let w = (row_bytes * 8) as u32;
    if h == 0 {
        return None;
    }
    let mut img = image::GrayAlphaImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let byte = bits[y as usize * row_bytes + x as usize / 8];
            let dot = byte >> (7 - x % 8) & 1 == 1;
            img.put_pixel(x, y, image::LumaA([0, if dot { 255 } else { 0 }]));
        }
    }
    let mut png = Vec::new();
    image::DynamicImage::ImageLumaA8(img).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
    Some((png, w, h))
}

/// Rough QR size in modules for `len` characters (version 1 = 21 modules, +4 per version).
fn qr_modules(len: usize) -> f32 {
    let caps = [17usize, 32, 53, 78, 106, 134, 154, 192, 230, 271, 321, 367, 425, 458, 520];
    let v = caps.iter().position(|&c| len <= c).map(|i| i + 1).unwrap_or(16);
    (17 + 4 * v) as f32
}

/// Parses ZPL at `dpmm` dots per mm (8 for 203 dpi, 12 for 300, 24 for 600).
pub fn parse(text: &str, dpmm: f32) -> Result<Imported, String> {
    let labels = text.matches("^XA").count() + text.matches("^xa").count();
    if labels == 0 {
        return Err("This is not a ZPL label file: it has no ^XA".into());
    }
    // The first label only: from the first ^XA to its ^XZ.
    let upper = text.to_ascii_uppercase();
    let start = upper.find("^XA").unwrap_or(0);
    let end = upper[start..].find("^XZ").map(|e| start + e).unwrap_or(text.len());
    let label = &text[start..end];

    let mm = |dots: f32| dots / dpmm;
    let mut project = Project::default();
    project.elements.clear();
    let mut skipped = BTreeSet::new();
    let (mut width, mut length) = (0f32, 0f32);
    let (mut home_x, mut home_y) = (0f32, 0f32);
    let mut default_font = Font { height: 30., width: 0., rotation: 0 };
    let mut field_rotation = 0u16;
    let (mut module, mut bar_height) = (2f32, 80f32);
    let mut f = Field::default();
    let mut variables = 0u32;

    for (name, p) in commands(label) {
        match name.as_str() {
            "XA" | "FX" | "LR" | "CI" | "PR" | "MD" | "PQ" | "MN" | "MM" | "MT" | "PO" | "LS" | "LT" | "MU" | "JM" | "CV" | "FR" | "PM" => {
                if name == "FR" {
                    f.reverse = true;
                }
                if name == "PO" && p.trim().eq_ignore_ascii_case("I") {
                    project.print_flip = true;
                }
            }
            "PW" => width = num(&p, 0).unwrap_or(0.),
            "LL" => length = num(&p, 0).unwrap_or(0.),
            "LH" => {
                home_x = num(&p, 0).unwrap_or(0.);
                home_y = num(&p, 1).unwrap_or(0.);
            }
            "FW" => field_rotation = rotation(part(&p, 0)).unwrap_or(0),
            "CF" => {
                let h = num(&p, 1).unwrap_or(default_font.height);
                default_font = Font { height: h, width: num(&p, 2).unwrap_or(0.), rotation: field_rotation };
            }
            "BY" => {
                module = num(&p, 0).unwrap_or(module);
                bar_height = num(&p, 2).unwrap_or(bar_height);
            }
            "FO" | "FT" => {
                f = Field { x: home_x + num(&p, 0).unwrap_or(0.), y: home_y + num(&p, 1).unwrap_or(0.), baseline: name == "FT", ..Default::default() };
            }
            "A" => {
                let orient = rotation(&p[1.min(p.len())..]).unwrap_or(field_rotation);
                let rest = p.split_once(',').map(|(_, r)| r).unwrap_or("");
                let h = num(rest, 0).unwrap_or(default_font.height);
                f.font = Some(Font { height: h, width: num(rest, 1).unwrap_or(0.), rotation: orient });
            }
            "FB" => {
                let align = match part(&p, 3).to_ascii_uppercase().as_str() {
                    "C" => Align::Center,
                    "R" => Align::Right,
                    _ => Align::Left,
                };
                f.block = Some((num(&p, 0).unwrap_or(0.), num(&p, 1).unwrap_or(1.) as u32, align));
            }
            "TB" => f.block = Some((num(&p, 1).unwrap_or(0.), 1, Align::Left)),
            "FH" => f.hex = Some(p.chars().next().unwrap_or('_')),
            "FN" => {
                let n = num(&p, 0).unwrap_or(1.) as u32;
                variables = variables.max(n);
                f.variable = Some(n);
            }
            "SN" | "SF" => {
                // A counter: start value, kept as LL Studio's {{serial:…}} with its padding.
                let start = part(&p, 0).trim_matches('"');
                let digits: String = start.chars().filter(|c| c.is_ascii_digit()).collect();
                f.serial = Some(if digits.is_empty() { "0001".into() } else { digits });
            }
            "BC" | "B3" | "BA" | "BE" | "B8" | "BU" | "B9" | "B2" | "BK" | "BQ" | "BX" | "B7" | "BO" | "B0" | "B1" | "BM" | "BP" | "BR" | "BF" | "BD" => {
                let format = match name.as_str() {
                    "BC" => BarcodeFormat::Code128,
                    "B3" => BarcodeFormat::Code39,
                    "BA" => BarcodeFormat::Code93,
                    "BE" => BarcodeFormat::Ean13,
                    "B8" => BarcodeFormat::Ean8,
                    "BU" => BarcodeFormat::UpcA,
                    "B9" => BarcodeFormat::UpcE,
                    "B2" => BarcodeFormat::Itf25,
                    "BK" => BarcodeFormat::Codabar,
                    "B1" => BarcodeFormat::Code11,
                    "BM" => BarcodeFormat::Msi,
                    "BP" => BarcodeFormat::Plessey,
                    "BX" => BarcodeFormat::DataMatrix,
                    "B7" => BarcodeFormat::Pdf417,
                    "BF" => BarcodeFormat::MicroPdf417,
                    "BD" => BarcodeFormat::MaxiCode,
                    // ^BR's 2nd parameter is the DataBar type: 5 Limited, 6 Expanded, else Omnidirectional.
                    "BR" => match part(&p, 1) {
                        "5" => BarcodeFormat::DataBarLimited,
                        "6" => BarcodeFormat::DataBarExpanded,
                        _ => BarcodeFormat::DataBar,
                    },
                    _ => BarcodeFormat::Aztec,
                };
                if name == "BQ" {
                    f.qr_mag = Some(num(&p, 2).unwrap_or(3.));
                } else {
                    let orient = rotation(part(&p, 0));
                    // Height is the 2nd parameter of the 1D codes; ^BC/^B3 print the text when "Y".
                    let (h, readable) = match name.as_str() {
                        "BC" => (num(&p, 1).unwrap_or(bar_height), part(&p, 2) != "N"),
                        "B3" | "B1" | "BM" | "BP" => (num(&p, 2).unwrap_or(bar_height), part(&p, 3) != "N"),
                        "BX" => (num(&p, 1).unwrap_or(module) * 20., false),
                        "B7" | "BO" | "B0" | "BF" => (num(&p, 1).unwrap_or(bar_height), false),
                        "BR" => (num(&p, 4).unwrap_or(bar_height), false),
                        "BD" => (0., false),
                        _ => (num(&p, 1).unwrap_or(bar_height), part(&p, 2) != "N"),
                    };
                    f.barcode = Some((format, h, readable));
                    if let Some(r) = orient {
                        f.font = Some(Font { rotation: r, ..f.font.unwrap_or(default_font) });
                    }
                }
            }
            "GB" => {
                let (w, h) = (num(&p, 0).unwrap_or(1.), num(&p, 1).unwrap_or(1.));
                let t = num(&p, 2).unwrap_or(1.).max(1.);
                let line = w <= t || h <= t;
                let mut e = Element::new(if line { Kind::Line } else { Kind::Rectangle }, "", mm(f.x), mm(f.y), mm(w.max(t)), mm(h.max(t)));
                e.stroke_mm = mm(t);
                if line {
                    if h <= t {
                        e.height = mm(t);
                    } else {
                        e.width = mm(t);
                        e.rotation = 90;
                    }
                } else {
                    e.fill = t * 2. >= w.min(h);
                    if num(&p, 4).unwrap_or(0.) > 0. {
                        e.shape = ShapeKind::RoundedRectangle;
                    }
                }
                project.elements.push(e);
            }
            "GC" | "GE" => {
                let (w, h) = if name == "GC" { let d = num(&p, 0).unwrap_or(10.); (d, d) } else { (num(&p, 0).unwrap_or(10.), num(&p, 1).unwrap_or(10.)) };
                let t = num(&p, if name == "GC" { 1 } else { 2 }).unwrap_or(1.).max(1.);
                let mut e = Element::new(Kind::Rectangle, "", mm(f.x), mm(f.y), mm(w), mm(h));
                e.shape = ShapeKind::Ellipse;
                e.stroke_mm = mm(t);
                e.fill = t * 2. >= w.min(h);
                project.elements.push(e);
            }
            "GD" => {
                let (w, h) = (num(&p, 0).unwrap_or(10.), num(&p, 1).unwrap_or(10.));
                let t = num(&p, 2).unwrap_or(1.).max(1.);
                let len = (w * w + h * h).sqrt();
                let mut e = Element::new(Kind::Line, "", mm(f.x), mm(f.y + h / 2.), mm(len), mm(t));
                e.stroke_mm = mm(t);
                let angle = (h / w.max(1.)).atan().to_degrees().round() as i32;
                let leans_left = part(&p, 4).eq_ignore_ascii_case("L");
                e.rotation = (if leans_left { angle } else { 360 - angle }).rem_euclid(360) as u16;
                project.elements.push(e);
            }
            "GF" => {
                let total = num(&p, 2).unwrap_or(0.) as usize;
                let row_bytes = num(&p, 3).unwrap_or(0.) as usize;
                let data = p.splitn(5, ',').nth(4).unwrap_or("");
                if let Some((png, w, h)) = graphic_rows(data, row_bytes, total).and_then(|bits| graphic_png(&bits, row_bytes)) {
                    let source = format!("zpl-graphic-{}.png", project.elements.len() + 1);
                    let mut e = Element::new(Kind::Image, source.clone(), mm(f.x), mm(f.y), mm(w as f32), mm(h as f32));
                    e.image = Some(EmbeddedImage { source, bytes: png });
                    project.elements.push(e);
                } else {
                    skipped.insert("^GF graphic it could not read".into());
                }
            }
            "FD" | "FV" => {
                let mut data = p.clone();
                if let Some(ind) = f.hex {
                    data = unhex(&data, ind);
                }
                if let Some(n) = f.variable {
                    data = format!("{{{{Field {n}}}}}");
                } else if let Some(start) = &f.serial {
                    data = format!("{{{{serial:{start}}}}}");
                }
                let font = f.font.unwrap_or(Font { rotation: field_rotation, ..default_font });
                if let Some(mag) = f.qr_mag {
                    // QR data starts with its error level and mode: "QA,", "MM,"…
                    let content = data.split_once(',').map(|(_, d)| d.to_string()).filter(|_| data.len() > 3).unwrap_or(data.clone());
                    let size = qr_modules(content.len()) * mag;
                    let mut e = Element::new(Kind::Qr, content, mm(f.x), mm(f.y), mm(size), mm(size));
                    e.qr_margin = 0;
                    project.elements.push(e);
                } else if let Some((format, h, readable)) = f.barcode.clone() {
                    let modules = crate::render::barcode_modules(&format, &data).unwrap_or(data.len() as u32 * 11 + 35) as f32;
                    let two_d = format.is_2d();
                    let (w, h) = match format {
                        // MaxiCode has one size: 28.14 × 26.91 mm.
                        BarcodeFormat::MaxiCode => (28.14 * dpmm, 26.91 * dpmm),
                        // MicroPDF417 is wider than tall: its own module grid at this module width.
                        BarcodeFormat::MicroPdf417 => crate::render::barcode_matrix(&format, &data)
                            .map(|m| (m.width() as f32 * module, m.height() as f32 * module))
                            .unwrap_or((h.max(module * 10.) * 2., h.max(module * 10.))),
                        _ if two_d => (h.max(module * 10.), h.max(module * 10.)),
                        _ => (modules * module, h),
                    };
                    let top = if f.baseline { f.y - h } else { f.y };
                    let extra = if readable && !two_d { 3. } else { 0. };
                    let mut e = Element::new(Kind::Barcode, data.clone(), mm(f.x), mm(top), mm(w), mm(h) + extra);
                    e.barcode_format = format;
                    e.human_readable = readable && !two_d;
                    e.rotation = font.rotation;
                    project.elements.push(e);
                } else {
                    let h = font.height.max(4.);
                    let lines = f.block.map(|b| b.1.max(1)).unwrap_or(1) as f32;
                    let chars = data.lines().map(|l| l.chars().count()).max().unwrap_or(1) as f32;
                    let char_w = if font.width > 0. { font.width } else { h * 0.55 };
                    let w = f.block.map(|b| b.0).filter(|w| *w > 0.).unwrap_or(chars * char_w);
                    let top = if f.baseline { f.y - h } else { f.y };
                    let mut e = Element::new(Kind::Text, data.replace("\\&", "\n"), mm(f.x), mm(top), mm(w), mm(h * lines * 1.1));
                    e.font_mm = mm(h);
                    e.rotation = font.rotation;
                    if let Some((_, _, align)) = f.block {
                        e.style.align = align;
                    }
                    if f.reverse {
                        e.wdfx_meta.insert("zplReverse".into(), "true".into());
                    }
                    project.elements.push(e);
                }
            }
            "FS" => f = Field::default(),
            "XZ" => {}
            other => {
                skipped.insert(format!("^{other}"));
            }
        }
    }
    let right = project.elements.iter().map(|e| e.x + e.width).fold(0f32, f32::max);
    let bottom = project.elements.iter().map(|e| e.y + e.height).fold(0f32, f32::max);
    project.width = if width > 0. { mm(width) } else { right.max(20.) + 2. };
    project.height = if length > 0. { mm(length) } else { bottom.max(10.) + 2. };
    project.name = "Imported ZPL label".into();
    if variables > 0 {
        project.wdfx_meta.insert("zplFields".into(), variables.to_string());
    }
    Ok(Imported { project, skipped, labels })
}

/// Opens a `.zpl` or `.prn` file at 203 dpi (8 dots per mm), the usual Zebra resolution.
pub fn load(path: &std::path::Path) -> Result<Imported, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse(&String::from_utf8_lossy(&bytes), 8.)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LABEL: &str = "^XA\n^PW406^LL203\n^CF0,30\n^FO20,20^FDLL Studio^FS\n^FO20,60^A0N,24,24^FB300,2,0,C^FDShelf_0Alabel^FH^FS\n^BY2,3,60^FO20,110^BCN,60,Y,N,N^FD12345678^FS\n^FO300,20^BQN,2,4^FDQA,https://p2label.com^FS\n^FO10,10^GB386,183,2^FS\n^FO200,150^GC30,2^FS\n^FO20,180^FN1^FDName^FS\n^PQ3\n^XZ\n^XA^FDsecond^FS^XZ";

    #[test]
    fn reads_size_text_barcodes_shapes_and_fields() {
        let i = parse(LABEL, 8.).unwrap();
        let p = &i.project;
        assert_eq!(i.labels, 2);
        assert!((p.width - 50.75).abs() < 0.01 && (p.height - 25.375).abs() < 0.01);
        let kinds: Vec<_> = p.elements.iter().map(|e| e.kind.clone()).collect();
        assert!(kinds.contains(&Kind::Text) && kinds.contains(&Kind::Barcode) && kinds.contains(&Kind::Qr) && kinds.contains(&Kind::Rectangle));
        let title = p.elements.iter().find(|e| e.content == "LL Studio").unwrap();
        assert!((title.x - 2.5).abs() < 0.01 && (title.font_mm - 3.75).abs() < 0.01);
        let block = p.elements.iter().find(|e| e.content.starts_with("Shelf")).unwrap();
        assert_eq!(block.style.align, Align::Center);
        let bar = p.elements.iter().find(|e| e.kind == Kind::Barcode).unwrap();
        assert_eq!(bar.content, "12345678");
        assert!(bar.human_readable);
        let qr = p.elements.iter().find(|e| e.kind == Kind::Qr).unwrap();
        assert_eq!(qr.content, "https://p2label.com");
        assert!(p.elements.iter().any(|e| e.content == "{{Field 1}}"));
        assert!(p.elements.iter().any(|e| e.shape == ShapeKind::Ellipse));
    }

    #[test]
    fn hex_escapes_and_graphics() {
        let i = parse("^XA^FO0,0^FH^FDA_41B^FS^FO0,10^GFA,4,4,2,FF00FF00^FS^XZ", 8.).unwrap();
        assert_eq!(i.project.elements[0].content, "AAB");
        let img = i.project.elements.iter().find(|e| e.kind == Kind::Image).unwrap();
        assert!(img.image.as_ref().unwrap().bytes.starts_with(&[0x89, b'P', b'N', b'G']));
        // Compressed: "I" repeats the next digit 3 times.
        assert_eq!(graphic_rows("IF0,", 2, 2).unwrap(), vec![0xFF, 0xF0]);
    }

    #[test]
    fn databar_micropdf_and_maxicode() {
        let zpl = "^XA^FO10,10^BRN,6,2,2,50^FD(01)09501101530003(3103)000150^FS^FO10,100^BRN,1,2,2,40^FD0950110153000^FS                   ^FO10,200^BFN,8,3^FDHELLO^FS^FO300,10^BD2,1,1^FDparcel^FS^XZ";
        let i = parse(zpl, 8.).unwrap();
        let formats: Vec<_> = i.project.elements.iter().map(|e| e.barcode_format.clone()).collect();
        assert_eq!(formats, [BarcodeFormat::DataBarExpanded, BarcodeFormat::DataBar, BarcodeFormat::MicroPdf417, BarcodeFormat::MaxiCode]);
        let maxi = &i.project.elements[3];
        assert!((maxi.width - 28.14).abs() < 0.01 && (maxi.height - 26.91).abs() < 0.01);
        // MicroPDF417 is wider than tall.
        assert!(i.project.elements[2].width > i.project.elements[2].height);
    }

    #[test]
    fn not_zpl() {
        assert!(parse("SIZE 50 mm,25 mm", 8.).is_err());
    }
}
