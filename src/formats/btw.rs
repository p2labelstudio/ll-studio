//! Native reader and in-place writer for BarTender `.btw` documents (BarTender 2016+
//! format family, verified against 11.5 / 2022 files). No BarTender installation is used.
//!
//! Container layout:
//! ```text
//! "\r\nBar Tender Format File\r\n" … text header … "<Metadata>…</Metadata>\r\n" dashes "\r\n"
//! 0x1A, archive version, fixed fields, u32 len + PNG preview, u32 len + PNG mask,
//! two bytes, zlib( MFC CArchive object graph )
//! ```
//! The archive is a standard MFC serialization: classes appear once as
//! `FFFF schema:u16 len:u16 name` and later as `0x8000 | index` back-references.
//! Design objects begin with the class tag, then `x, y` as int32 mils (thousandths of an
//! inch, at the object's reference point), three int32 fields (the third is the rotation in
//! quarter turns) and the data-source path string. Field positions after that were
//! established by comparing all 19 sample documents with BarTender's own object model.
use crate::model::*;
use crate::fonts::LabelFont;
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use std::io::{Read, Write};
use std::path::Path;

const MAGIC: &[u8] = b"\r\nBar Tender Format File";
/// Every design object's name is followed by this 15-byte class GUID fragment.
const NAME_GUID: [u8; 15] = [
    0x8b, 0xe6, 0x9c, 0xe2, 0x82, 0xd6, 0x2b, 0x46, 0x96, 0x35, 0x19, 0xdc, 0x91, 0xa0, 0x38,
];
const DESIGN_CLASSES: &[&str] = &[
    "TextData",
    "TableData",
    "BcQrcodeData",
    "BcC128Data",
    "BcC39Data",
    "BcEan13Data",
    "BcDataMatrixData",
    "BcPdf417Data",
    "PictureData",
    "ShapeData",
    "LineData",
    "BoxData",
];

/// Records serialized after the design objects.
const DOCUMENT_CLASSES: &[&str] = &["BackgroundData", "DialogData", "NumberFormatData"];

fn mils(v: i32) -> f32 {
    v as f32 * 0.0254
}
fn to_mils(mm: f32) -> i32 {
    (mm / 0.0254).round() as i32
}
fn i32_at(b: &[u8], p: usize) -> Option<i32> {
    b.get(p..p + 4)
        .map(|s| i32::from_le_bytes(s.try_into().unwrap()))
}
fn u32_at(b: &[u8], p: usize) -> Option<u32> {
    i32_at(b, p).map(|v| v as u32)
}
fn find(hay: &[u8], needle: &[u8], from: usize, to: usize) -> Option<usize> {
    let to = to.min(hay.len());
    if from >= to || needle.is_empty() {
        return None;
    }
    hay[from..to]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|i| i + from)
}

/// MFC wide `CString`: `FF FE FF` then a length prefix (u8, or FF + u16, or FFFF + u32).
fn wstr(b: &[u8], p: usize) -> Option<(String, usize)> {
    if b.get(p..p + 3)? != [0xff, 0xfe, 0xff] {
        return None;
    }
    let mut q = p + 3;
    let mut len = *b.get(q)? as usize;
    q += 1;
    if len == 0xff {
        len = u16::from_le_bytes(b.get(q..q + 2)?.try_into().ok()?) as usize;
        q += 2;
        if len == 0xffff {
            len = u32_at(b, q)? as usize;
            q += 4;
        }
    }
    let raw = b.get(q..q + len * 2)?;
    let units: Vec<u16> = raw
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    Some((String::from_utf16_lossy(&units), q + len * 2))
}
fn encode_wstr(s: &str) -> Vec<u8> {
    let units: Vec<u16> = s.encode_utf16().collect();
    let mut out = vec![0xff, 0xfe, 0xff];
    if units.len() < 0xff {
        out.push(units.len() as u8);
    } else if units.len() < 0xfffe {
        out.push(0xff);
        out.extend((units.len() as u16).to_le_bytes());
    } else {
        out.extend([0xff, 0xff, 0xff]);
        out.extend((units.len() as u32).to_le_bytes());
    }
    for u in units {
        out.extend(u.to_le_bytes());
    }
    out
}
/// MFC narrow `CStringA` (used for embedded UTF-8 XML).
fn astr(b: &[u8], p: usize) -> Option<(String, usize)> {
    let mut q = p;
    let mut len = *b.get(q)? as usize;
    q += 1;
    if len == 0xff {
        len = u16::from_le_bytes(b.get(q..q + 2)?.try_into().ok()?) as usize;
        q += 2;
        if len == 0xffff {
            len = u32_at(b, q)? as usize;
            q += 4;
        }
    }
    Some((
        String::from_utf8_lossy(b.get(q..q + len)?).into_owned(),
        q + len,
    ))
}
fn encode_astr(s: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let n = s.len();
    if n < 0xff {
        out.push(n as u8);
    } else if n < 0xfffe {
        out.push(0xff);
        out.extend((n as u16).to_le_bytes());
    } else {
        out.extend([0xff, 0xff, 0xff]);
        out.extend((n as u32).to_le_bytes());
    }
    out.extend(s.as_bytes());
    out
}

/// The parts of a document file around its compressed object archive.
pub struct Container {
    text: Vec<u8>,
    fixed: Vec<u8>,
    previews: Vec<Vec<u8>>,
    trailer: Vec<u8>,
    pub body: Vec<u8>,
}

impl Container {
    pub fn parse(data: &[u8]) -> Result<Self, String> {
        if !data.starts_with(MAGIC) {
            return Err("Not a BarTender document".into());
        }
        let meta_end = find(data, b"</Metadata>", 0, 64 * 1024)
            .ok_or("BarTender document header is incomplete")?;
        let dashes = find(data, b"\r\n---", meta_end, meta_end + 64)
            .ok_or("BarTender document header is incomplete")?;
        let bin = find(data, b"-\r\n", dashes + 2, dashes + 200).ok_or("Bad header")? + 3;
        let text = data[..bin].to_vec();
        let mut previews = Vec::new();
        // 0x1A, archive version, 8 bytes, version, two ints, document comment, one int.
        let comment_end = wstr(data, bin + 25).ok_or("BarTender header is damaged")?.1;
        let fixed_end = comment_end + 4;
        let fixed = data.get(bin..fixed_end).ok_or("Truncated header")?.to_vec();
        let mut cursor = fixed_end;
        if data.get(fixed_end + 4..fixed_end + 12) == Some(b"\x89PNG\r\n\x1a\n") {
            for _ in 0..2 {
                let len = u32_at(data, cursor).ok_or("Truncated preview")? as usize;
                let start = cursor + 4;
                if data.get(start..start + 8) != Some(b"\x89PNG\r\n\x1a\n") {
                    break;
                }
                previews.push(
                    data.get(start..start + len)
                        .ok_or("Truncated preview")?
                        .to_vec(),
                );
                cursor = start + len;
            }
        }
        let zlib = (cursor..(cursor + 64).min(data.len().saturating_sub(1)))
            .find(|&p| data[p] == 0x78 && matches!(data[p + 1], 0x01 | 0x5e | 0x9c | 0xda))
            .ok_or("BarTender document has no object archive")?;
        let trailer = data[cursor..zlib].to_vec();
        let mut body = Vec::new();
        ZlibDecoder::new(&data[zlib..])
            .take(256 * 1024 * 1024)
            .read_to_end(&mut body)
            .map_err(|e| format!("BarTender archive: {e}"))?;
        Ok(Self {
            text,
            fixed,
            previews,
            trailer,
            body,
        })
    }
    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        let mut out = self.text.clone();
        out.extend(&self.fixed);
        for preview in &self.previews {
            out.extend((preview.len() as u32).to_le_bytes());
            out.extend(preview);
        }
        out.extend(&self.trailer);
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&self.body).map_err(|e| e.to_string())?;
        out.extend(encoder.finish().map_err(|e| e.to_string())?);
        Ok(out)
    }
    fn header_value(&self, tag: &str) -> Option<String> {
        let text = String::from_utf8_lossy(&self.text);
        let open = format!("<{tag}>");
        let start = text.find(&open)? + open.len();
        let end = text[start..].find(&format!("</{tag}>"))? + start;
        Some(text[start..end].to_string())
    }
    pub fn printer(&self) -> Option<String> {
        self.header_value("Printer")
    }
}

#[derive(Debug, Clone)]
struct LogFont {
    pos: usize,
    height: i32,
    weight: i32,
    italic: bool,
    face: String,
}

/// `LOGFONTW` detected by a negative em height, a standard weight and a face name.
fn logfont_at(b: &[u8], q: usize) -> Option<LogFont> {
    let h = i32_at(b, q)?;
    let w = i32_at(b, q + 4)?;
    let esc = i32_at(b, q + 8)?;
    let weight = i32_at(b, q + 16)?;
    if !(-2000..0).contains(&h)
        || !(0..2000).contains(&w)
        || esc != 0
        || weight % 100 != 0
        || !(0..=900).contains(&weight)
        || *b.get(q + 20)? > 1
    {
        return None;
    }
    let raw = b.get(q + 28..q + 92)?;
    let units: Vec<u16> = raw
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|u| *u != 0)
        .collect();
    let face = String::from_utf16(&units).ok()?;
    if face.chars().count() < 2
        || !face
            .chars()
            .all(|c| c.is_alphanumeric() || " -_".contains(c))
    {
        return None;
    }
    Some(LogFont {
        pos: q,
        height: h,
        weight,
        italic: b[q + 20] == 1,
        face,
    })
}
fn logfonts(b: &[u8], from: usize, to: usize) -> Vec<LogFont> {
    let mut out = Vec::new();
    let mut q = from;
    while q + 92 < to.min(b.len()) {
        if let Some(f) = logfont_at(b, q) {
            q += 92;
            out.push(f);
        } else {
            q += 1;
        }
    }
    out
}

/// A data-source value: the string after the input-mask placeholder string.
#[derive(Debug, Clone)]
struct Run {
    start: usize,
    end: usize,
    value: String,
}
fn runs(b: &[u8], from: usize, to: usize) -> Vec<Run> {
    let mask: Vec<u8> = "(???) ???-????"
        .encode_utf16()
        .flat_map(|u| u.to_le_bytes())
        .collect();
    let mut out = Vec::new();
    let mut q = from;
    while let Some(m) = find(b, &mask, q, to) {
        let Some((_, after)) = wstr(b, m - 4).or_else(|| wstr(b, m - 6)) else {
            q = m + mask.len();
            continue;
        };
        let p = after + wstr(b, after).map_or(0, |(_, e)| e - after) + 4;
        if let Some((value, end)) = wstr(b, p) {
            out.push(Run {
                start: p,
                end,
                value,
            });
            q = end;
        } else {
            q = m + mask.len();
        }
    }
    out
}

#[derive(Debug, Clone)]
struct RawObject {
    class: String,
    pos: usize,
    end: usize,
    name: String,
}

fn class_tags(b: &[u8]) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut p = 0;
    while p + 8 < b.len() {
        if b[p] == 0xff && b[p + 1] == 0xff {
            let schema = u16::from_le_bytes([b[p + 2], b[p + 3]]);
            let len = u16::from_le_bytes([b[p + 4], b[p + 5]]) as usize;
            if schema < 64 && (3..=40).contains(&len) {
                if let Some(name) = b.get(p + 6..p + 6 + len) {
                    if name[0].is_ascii_alphabetic() && name.iter().all(u8::is_ascii_alphanumeric) {
                        out.push((p + 6 + len, String::from_utf8_lossy(name).into_owned()));
                        p += 6 + len;
                        continue;
                    }
                }
            }
        }
        p += 1;
    }
    out
}

fn name_after(b: &[u8], from: usize, to: usize) -> Option<String> {
    let guid = find(b, &NAME_GUID, from, to)?;
    (0..200).find_map(|len| {
        let start = guid.checked_sub(len * 2 + 4)?;
        let (s, end) = wstr(b, start)?;
        (end == guid && s.encode_utf16().count() == len).then_some(s)
    })
}

/// Finds every design object in archive order.
fn objects(b: &[u8]) -> Vec<RawObject> {
    let classes = class_tags(b);
    // MFC numbers classes and objects in one sequence starting at 1; a new class takes one
    // index for itself and one for its first object, every later object one more.
    let mut index = 1u32;
    let mut known: Vec<(u32, String)> = Vec::new();
    for (i, (p, name)) in classes.iter().enumerate() {
        known.push((index, name.clone()));
        index += 2;
        let end = classes.get(i + 1).map_or(b.len(), |c| c.0);
        for (k, _) in &known {
            let tag = (0x8000 | *k as u16).to_le_bytes();
            index += b[*p..end].windows(2).filter(|w| *w == tag).count() as u32;
        }
    }
    let design: Vec<(u16, &str)> = known
        .iter()
        .filter(|(_, n)| DESIGN_CLASSES.contains(&n.as_str()))
        .map(|(i, n)| ((0x8000 | *i) as u16, n.as_str()))
        .collect();
    let mut starts: Vec<(usize, String)> = classes
        .iter()
        .filter(|(_, n)| DESIGN_CLASSES.contains(&n.as_str()))
        .cloned()
        .collect();
    for p in 2..b.len().saturating_sub(26) {
        let tag = u16::from_le_bytes([b[p - 2], b[p - 1]]);
        let Some((_, class)) = design.iter().find(|(t, _)| *t == tag) else {
            continue;
        };
        if b[p + 20..p + 23] != [0xff, 0xfe, 0xff] {
            continue;
        }
        let (x, y) = (i32_at(b, p).unwrap_or(-1), i32_at(b, p + 4).unwrap_or(-1));
        if (-50_000..200_000).contains(&x) && (-50_000..200_000).contains(&y) {
            starts.push((p, class.to_string()));
        }
    }
    starts.sort_by_key(|s| s.0);
    starts.dedup_by_key(|s| s.0);
    let mut out = Vec::new();
    for (i, (pos, class)) in starts.iter().enumerate() {
        // An object ends at the next object or at the next newly introduced class,
        // whichever comes first (document-level records follow the last object).
        let next_object = starts.get(i + 1).map_or(b.len(), |s| s.0);
        let next_class = classes
            .iter()
            .filter(|(_, n)| DOCUMENT_CLASSES.contains(&n.as_str()))
            .map(|(p, _)| *p)
            .find(|p| *p > *pos + 8)
            .unwrap_or(b.len());
        let end = next_object.min(next_class);
        let name = if class == "TableData" {
            table_xml(b, *pos, end)
                .and_then(|(xml, _, _)| xml_attr(&xml, "Table", "Name"))
                .unwrap_or_else(|| "Table".into())
        } else {
            name_after(b, *pos, end).unwrap_or_default()
        };
        out.push(RawObject {
            class: class.clone(),
            pos: *pos,
            end,
            name,
        });
    }
    out
}

fn table_xml(b: &[u8], from: usize, to: usize) -> Option<(String, usize, usize)> {
    let xml = find(b, b"<?xml", from, to)?;
    // Length prefix precedes the text: 1 byte, or FF + u16.
    for back in [3usize, 1, 7] {
        let start = xml.checked_sub(back)?;
        if let Some((s, end)) = astr(b, start) {
            if s.starts_with("<?xml") {
                return Some((s, start, end));
            }
        }
    }
    None
}
fn xml_attr(xml: &str, tag: &str, attr: &str) -> Option<String> {
    let doc = roxmltree::Document::parse(xml).ok()?;
    let node = doc.descendants().find(|n| n.has_tag_name(tag))?;
    node.attribute(attr).map(str::to_string)
}
fn inches(v: &str) -> Option<f32> {
    v.trim()
        .trim_end_matches("in")
        .trim()
        .parse::<f32>()
        .ok()
        .map(|i| i * 25.4)
}

fn page_size(b: &[u8]) -> Option<(f32, f32)> {
    // Page setup: FFFF 0000 FFFF ?? 01 00 00, paper W/H, three ints, side gaps, label W/H.
    for p in 0..b.len().saturating_sub(48) {
        if b[p..p + 6] == [0xff, 0xff, 0, 0, 0xff, 0xff] && b[p + 7..p + 10] == [1, 0, 0] {
            let w = i32_at(b, p + 10 + 28)?;
            let h = i32_at(b, p + 10 + 32)?;
            if (40..40_000).contains(&w) && (40..40_000).contains(&h) {
                return Some((mils(w), mils(h)));
            }
        }
    }
    None
}

fn template_size(text: &str) -> Option<(f32, f32)> {
    let (w, rest) = text.split_once(" x ")?;
    let (h, unit) = rest.trim().split_once(' ')?;
    let factor = match unit.trim() {
        "mm" => 1.,
        "in" | "\"" => 25.4,
        "cm" => 10.,
        _ => return None,
    };
    Some((
        w.trim().parse::<f32>().ok()? * factor,
        h.trim().parse::<f32>().ok()? * factor,
    ))
}

/// Printer-resident ("device") fonts are laid out by BarTender with metrics from the
/// printer driver. Measured against BarTender renders, the 4BARCODE driver's sans font
/// runs 9% narrower than Arial; other drivers' fonts are close to the substitute.
fn device_font_width(printer: &str) -> f32 {
    if printer.to_ascii_lowercase().contains("4barcode") {
        0.9
    } else {
        1.
    }
}

fn text_style(font: Option<&LogFont>, printer: &str) -> (TextStyle, f32) {
    let Some(f) = font else {
        return (
            TextStyle {
                fit: false,
                ..Default::default()
            },
            3.,
        );
    };
    (
        TextStyle {
            family: f.face.clone(),
            bold: f.weight >= 600,
            italic: f.italic,
            align: Align::Left,
            wrap: false,
            fit: false,
            width_scale: if crate::fonts::is_installed(&f.face) {
                1.
            } else {
                device_font_width(printer)
            },
            ..Default::default()
        },
        // LOGFONT height is the negative em height in twips.
        (-f.height) as f32 / 20. * 25.4 / 72.,
    )
}

fn parse_object(b: &[u8], o: &RawObject, font: &LabelFont, printer: &str) -> Option<Element> {
    // Tables serialize as embedded XML rather than the common object header.
    let table = o.class == "TableData";
    let x = if table { 0 } else { i32_at(b, o.pos)? };
    let y = if table { 0 } else { i32_at(b, o.pos + 4)? };
    let quarter_turns = i32_at(b, o.pos + 16).unwrap_or(0).rem_euclid(4) as u16;
    let anchor = if table {
        Anchor::TopLeft
    } else {
        let (_, after_source) = wstr(b, o.pos + 20)?;
        Anchor::from_index(*b.get(after_source + 19).unwrap_or(&0))
    };
    let mut e = Element::new(Kind::Text, "", 0., 0., 1., 1.);
    e.name = o.name.clone();
    e.anchor = anchor;
    e.native = Some(NativeRef {
        name: o.name.clone(),
    });
    let rs = runs(b, o.pos, o.end);
    let fonts = logfonts(b, o.pos, o.end);
    let (w, h);
    match o.class.as_str() {
        "TextData" => {
            e.content = rs
                .iter()
                .map(|r| r.value.as_str())
                .collect::<String>()
                .replace("\r\n", "\n")
                .replace('\r', "\n");
            let last_font = rs
                .last()
                .and_then(|r| fonts.iter().find(|f| f.pos > r.end))
                .or(fonts.first());
            let (style, font_mm) = text_style(last_font, printer);
            e.style = style;
            e.font_mm = font_mm.max(0.5);
            let first_end = rs.first().map_or(o.pos, |r| r.end);
            let paragraph = b.get(first_end + 21) == Some(&1);
            let wrap = paragraph
                .then(|| i32_at(b, first_end + 33))
                .flatten()
                .filter(|w| (10..40_000).contains(w))
                .map(mils);
            e.style.wrap = wrap.is_some();
            e.style.align = match anchor.fractions().0 {
                f if f >= 1. => Align::Right,
                f if f > 0. => Align::Center,
                _ => Align::Left,
            };
            let (mw, mh) = crate::render::measure_text(&e.content, &e.style, e.font_mm, wrap, font);
            // A little slack avoids clipping when installed faces differ from printer fonts.
            w = wrap.unwrap_or(mw * 1.04 + 0.2);
            h = mh;
        }
        "BcQrcodeData" | "BcC128Data" | "BcC39Data" | "BcEan13Data" | "BcDataMatrixData"
        | "BcPdf417Data" => {
            e.kind = if o.class == "BcQrcodeData" {
                Kind::Qr
            } else {
                Kind::Barcode
            };
            e.barcode_format = match o.class.as_str() {
                "BcC39Data" => BarcodeFormat::Code39,
                "BcEan13Data" => BarcodeFormat::Ean13,
                "BcDataMatrixData" => BarcodeFormat::DataMatrix,
                "BcPdf417Data" => BarcodeFormat::Pdf417,
                _ => BarcodeFormat::Code128,
            };
            let first = rs.first()?;
            e.content = first.value.clone();
            // The value is written twice; size fields follow the second copy.
            let second_end = wstr(b, first.end + 1).map_or(first.end, |(_, end)| end);
            let xdim = i32_at(b, second_end + 16).filter(|v| (100..100_000).contains(v));
            let bar_h = b
                .get(second_end + 22..second_end + 26)
                .map(|s| i32::from_le_bytes(s.try_into().unwrap()))
                .filter(|v| (10..40_000).contains(v));
            let xdim_mm = xdim.map_or(0.33, |v| v as f32 / 100. * 0.0254);
            let (style, font_mm) = text_style(fonts.first(), printer);
            e.style = TextStyle {
                align: Align::Center,
                ..style
            };
            e.font_mm = font_mm.max(0.5);
            if e.kind == Kind::Qr {
                e.qr_margin = 0;
                e.qr_ecc = QrEcc::M;
                e.human_readable = true;
                let modules = crate::render::qr_code(&e, &e.content).map_or(21, |q| q.width());
                w = modules as f32 * xdim_mm;
                h = w + crate::render::HR_GAP_MM + crate::render::hr_text_height(e.font_mm);
            } else {
                e.human_readable = true;
                let modules =
                    crate::render::barcode_modules(&e.barcode_format, &e.content).unwrap_or(60);
                w = modules as f32 * xdim_mm;
                h = bar_h.map_or(10., mils)
                    + crate::render::HR_GAP_MM
                    + crate::render::hr_text_height(e.font_mm);
            }
        }
        "ShapeData" | "BoxData" | "LineData" => {
            e.kind = Kind::Rectangle;
            let guid = find(b, &NAME_GUID, o.pos, o.end)? + NAME_GUID.len();
            let shape_name =
                (guid..guid + 16).find_map(|p| wstr(b, p).filter(|(s, _)| !s.is_empty()));
            let (shape, after) = shape_name.unwrap_or((String::new(), guid));
            e.shape = match shape.to_ascii_lowercase().as_str() {
                s if s.contains("chevron") => ShapeKind::Chevron,
                s if s.contains("ellipse") || s.contains("circle") => ShapeKind::Ellipse,
                s if s.contains("triangle") => ShapeKind::Triangle,
                s if s.contains("arrow") => ShapeKind::Arrow,
                s if s.contains("round") => ShapeKind::RoundedRectangle,
                _ => ShapeKind::Rectangle,
            };
            // i32 count, "Thickness", f32 thickness (points), then height and width (mils).
            let thickness = find(b, &encode_wstr("Thickness"), after, after + 64);
            let (stroke_pt, dims) = match thickness {
                Some(t) => {
                    let p = t + encode_wstr("Thickness").len();
                    let pt = b
                        .get(p..p + 4)
                        .map(|s| f32::from_le_bytes(s.try_into().unwrap()))
                        .unwrap_or(1.);
                    (pt, p + 4)
                }
                None => (1., after + 4),
            };
            e.stroke_mm = (stroke_pt * 25.4 / 72.).clamp(0.1, 5.) + 0.15;
            h = i32_at(b, dims)
                .filter(|v| (1..100_000).contains(v))
                .map_or(5., mils);
            w = i32_at(b, dims + 4)
                .filter(|v| (1..100_000).contains(v))
                .map_or(5., mils);
            e.rotation = quarter_turns * 90;
        }
        "PictureData" => {
            e.kind = Kind::Image;
            let png = find(b, b"\x89PNG\r\n\x1a\n", o.pos, o.end)?;
            let len = u32_at(b, png - 4)? as usize;
            let bytes = b.get(png..png + len)?.to_vec();
            let source = format!(
                "{}.png",
                if o.name.is_empty() {
                    "picture"
                } else {
                    &o.name
                }
            );
            e.content = source.clone();
            e.image = Some(EmbeddedImage { source, bytes });
            // Size (height, width in mils) sits just before the first error-handling string.
            let marker: Vec<u8> = "<ErrorHandling>"
                .encode_utf16()
                .flat_map(|u| u.to_le_bytes())
                .collect();
            let err = find(b, &marker, o.pos, png);
            let pair = err.and_then(|p| {
                (p.saturating_sub(40)..p).rev().find_map(|q| {
                    let (hh, ww, k) = (i32_at(b, q)?, i32_at(b, q + 4)?, i32_at(b, q + 8)?);
                    ((1..100_000).contains(&hh) && (1..100_000).contains(&ww) && k == 1000)
                        .then_some((hh, ww))
                })
            });
            let (hh, ww) = pair.unwrap_or((500, 500));
            h = mils(hh);
            w = mils(ww);
            e.rotation = quarter_turns * 90;
        }
        "TableData" => {
            let (xml, _, _) = table_xml(b, o.pos, o.end)?;
            let doc = roxmltree::Document::parse(&xml).ok()?;
            let table = doc.descendants().find(|n| n.has_tag_name("Table"))?;
            w = table
                .attribute("FixedWidth")
                .and_then(inches)
                .unwrap_or(20.);
            h = table
                .attribute("FixedHeight")
                .and_then(inches)
                .unwrap_or(10.);
            let rows = doc
                .descendants()
                .filter(|n| n.has_tag_name("TableRow"))
                .count()
                .max(1);
            let cols = doc
                .descendants()
                .filter(|n| n.has_tag_name("TableColumn"))
                .count()
                .max(1);
            e.kind = Kind::Table;
            e.content = vec![vec![""; cols].join("\t"); rows].join("\n");
            e.anchor = match table.attribute("ReferencePoint").unwrap_or("TopLeft") {
                "TopCenter" => Anchor::TopCenter,
                "TopRight" => Anchor::TopRight,
                "CenterLeft" => Anchor::CenterLeft,
                "Center" => Anchor::Center,
                "CenterRight" => Anchor::CenterRight,
                "BottomLeft" => Anchor::BottomLeft,
                "BottomCenter" => Anchor::BottomCenter,
                "BottomRight" => Anchor::BottomRight,
                _ => Anchor::TopLeft,
            };
            e.stroke_mm = 0.3;
            let px = table.attribute("Position.X").and_then(inches);
            let py = table.attribute("Position.Y").and_then(inches);
            if let (Some(px), Some(py)) = (px, py) {
                let (fx, fy) = e.anchor.fractions();
                e.x = px - fx * w;
                e.y = py - fy * h;
                e.width = w;
                e.height = h;
                return Some(e);
            }
        }
        _ => return None,
    }
    let (fx, fy) = anchor.fractions();
    e.width = w.max(0.2);
    e.height = h.max(0.2);
    e.x = mils(x) - fx * e.width;
    e.y = mils(y) - fy * e.height;
    Some(e)
}

/// Reads a document into an editable project.
pub fn read(data: &[u8], name: &str, font: &LabelFont) -> Result<Project, String> {
    let container = Container::parse(data)?;
    let b = &container.body;
    let (width, height) = page_size(b)
        .or_else(|| {
            container
                .header_value("TemplateSize")
                .and_then(|s| template_size(&s))
        })
        .ok_or("Could not determine the BarTender label size")?;
    let mut project = Project {
        name: name.to_string(),
        width: width.clamp(1., 1000.),
        height: height.clamp(1., 1000.),
        elements: Vec::new(),
        ..Default::default()
    };
    let mut skipped = Vec::new();
    let printer = container.printer().unwrap_or_default();
    for raw in objects(b) {
        match parse_object(b, &raw, font, &printer) {
            Some(element) => project.elements.push(element),
            None => skipped.push(format!("{} ({})", raw.name, raw.class)),
        }
    }
    if let Some(printer) = container.printer() {
        project.wdfx_meta.insert("btPrinterHint".into(), printer);
    }
    // Table cells are separate text objects drawn after the grid; BarTender paints
    // tables beneath their cells, which matches archive order.
    project.validate()?;
    if !skipped.is_empty() {
        project
            .wdfx_meta
            .insert("btSkipped".into(), skipped.join(", "));
    }
    Ok(project)
}

pub fn load(path: &Path, font: &LabelFont) -> Result<Project, String> {
    let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if data.len() > 64 * 1024 * 1024 {
        return Err("BarTender document exceeds 64 MB".into());
    }
    let name = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    read(&data, &name, font)
}

/// Objects that native saving cannot express faithfully.
pub fn unsupported_edits(original: &Project, edited: &Project) -> Vec<String> {
    let mut problems = Vec::new();
    let names: Vec<&str> = edited
        .elements
        .iter()
        .filter_map(|e| e.native.as_ref().map(|n| n.name.as_str()))
        .collect();
    for e in &edited.elements {
        if e.native.is_none() {
            let label = if e.name.is_empty() {
                e.kind.label()
            } else {
                &e.name
            };
            problems.push(format!("new object “{label}”"));
        }
    }
    for e in &original.elements {
        if let Some(n) = &e.native {
            if !names.contains(&n.name.as_str()) {
                problems.push(format!("deleted object “{}”", n.name));
            }
        }
    }
    let order: Vec<&str> = original
        .elements
        .iter()
        .filter_map(|e| e.native.as_ref().map(|n| n.name.as_str()))
        .filter(|n| names.contains(n))
        .collect();
    if order != names {
        problems.push("changed stacking order".into());
    }
    if (original.width - edited.width).abs() > 0.05
        || (original.height - edited.height).abs() > 0.05
    {
        problems.push("changed label size".into());
    }
    problems
}

struct Patch {
    start: usize,
    end: usize,
    bytes: Vec<u8>,
}

/// Writes `edited` by patching the original document's archive. Supports changes to text
/// and barcode values, position, size and font size of existing objects.
pub fn save(original_bytes: &[u8], edited: &Project, font: &LabelFont) -> Result<Vec<u8>, String> {
    let mut container = Container::parse(original_bytes)?;
    let original = read(original_bytes, &edited.name, font)?;
    let problems = unsupported_edits(&original, edited);
    if !problems.is_empty() {
        return Err(format!(
            "This BarTender document can be saved natively only with edits to existing objects. \
             Unsupported here: {}. Save as LL Studio (.lsp) or WDFX instead.",
            problems.join(", ")
        ));
    }
    let b = container.body.clone();
    let raws = objects(&b);
    let mut patches: Vec<Patch> = Vec::new();
    for e in &edited.elements {
        let Some(native) = &e.native else { continue };
        let Some(raw) = raws.iter().find(|r| r.name == native.name) else {
            continue;
        };
        let Some(before) = original
            .elements
            .iter()
            .find(|o| o.native.as_ref() == Some(native))
        else {
            continue;
        };
        if e.kind != before.kind {
            return Err(format!(
                "“{}” changed type; BarTender cannot store that natively",
                native.name
            ));
        }
        // Reference point from the edited box.
        let (fx, fy) = e.anchor.fractions();
        let ax = to_mils(e.x + fx * e.width);
        let ay = to_mils(e.y + fy * e.height);
        if raw.class == "TableData" {
            if let Some((xml, start, end)) = table_xml(&b, raw.pos, raw.end) {
                let px = format!("{:.3} in", (e.x + fx * e.width) / 25.4);
                let py = format!("{:.3} in", (e.y + fy * e.height) / 25.4);
                let xml = replace_attr(&xml, "Position.X", &px);
                let xml = replace_attr(&xml, "Position.Y", &py);
                let xml = replace_attr(&xml, "FixedWidth", &format!("{:.3} in", e.width / 25.4));
                let xml = replace_attr(&xml, "FixedHeight", &format!("{:.3} in", e.height / 25.4));
                patches.push(Patch {
                    start,
                    end,
                    bytes: encode_astr(&xml),
                });
            }
            continue;
        }
        let mut xy = ax.to_le_bytes().to_vec();
        xy.extend(ay.to_le_bytes());
        patches.push(Patch {
            start: raw.pos,
            end: raw.pos + 8,
            bytes: xy,
        });
        let rs = runs(&b, raw.pos, raw.end);
        if e.content != before.content && matches!(e.kind, Kind::Text | Kind::Qr | Kind::Barcode) {
            if e.content.contains("{{") {
                return Err(format!(
                    "“{}” uses a data field; BarTender data connections are not written natively",
                    native.name
                ));
            }
            if matches!(e.kind, Kind::Qr | Kind::Barcode) {
                let first = rs.first().ok_or("Barcode value not found")?;
                patches.push(Patch {
                    start: first.start,
                    end: first.end,
                    bytes: encode_wstr(&e.content),
                });
                if let Some((_, end2)) = wstr(&b, first.end + 1) {
                    patches.push(Patch {
                        start: first.end + 1,
                        end: end2,
                        bytes: encode_wstr(&e.content),
                    });
                }
            } else {
                for (i, run) in rs.iter().enumerate() {
                    patches.push(Patch {
                        start: run.start,
                        end: run.end,
                        bytes: encode_wstr(if i == 0 { &e.content } else { "" }),
                    });
                }
            }
        }
        if (e.font_mm - before.font_mm).abs() > 0.01 && e.kind.is_text() {
            let twips = -((e.font_mm * 72. / 25.4) * 20.).round() as i32;
            for f in logfonts(&b, raw.pos, raw.end) {
                patches.push(Patch {
                    start: f.pos,
                    end: f.pos + 4,
                    bytes: twips.to_le_bytes().to_vec(),
                });
            }
        }
        if e.kind == Kind::Text && e.style.wrap && (e.width - before.width).abs() > 0.01 {
            if let Some(first) = rs.first() {
                patches.push(Patch {
                    start: first.end + 33,
                    end: first.end + 37,
                    bytes: to_mils(e.width).to_le_bytes().to_vec(),
                });
            }
        }
        let resized =
            (e.width - before.width).abs() > 0.01 || (e.height - before.height).abs() > 0.01;
        if resized && matches!(e.kind, Kind::Qr | Kind::Barcode) {
            if let Some(first) = rs.first() {
                let second_end = wstr(&b, first.end + 1).map_or(first.end, |(_, end)| end);
                let modules = if e.kind == Kind::Qr {
                    crate::render::qr_code(e, &e.content)
                        .map(|q| q.width() as u32)
                        .ok()
                } else {
                    crate::render::barcode_modules(&e.barcode_format, &e.content)
                };
                if let Some(m) = modules {
                    let xdim = (e.width / m as f32 / 0.0254 * 100.).round() as i32;
                    patches.push(Patch {
                        start: second_end + 16,
                        end: second_end + 20,
                        bytes: xdim.to_le_bytes().to_vec(),
                    });
                }
                if e.kind == Kind::Barcode {
                    let text = if e.human_readable {
                        crate::render::HR_GAP_MM + crate::render::hr_text_height(e.font_mm)
                    } else {
                        0.
                    };
                    let bar = to_mils(e.height - text);
                    patches.push(Patch {
                        start: second_end + 22,
                        end: second_end + 26,
                        bytes: bar.max(10).to_le_bytes().to_vec(),
                    });
                }
            }
        }
        if resized && e.kind == Kind::Rectangle {
            let size = encode_wstr("Thickness");
            if let Some(t) = find(&b, &size, raw.pos, raw.end) {
                let p = t + size.len() + 4;
                let mut hw = to_mils(e.height).to_le_bytes().to_vec();
                hw.extend(to_mils(e.width).to_le_bytes());
                patches.push(Patch {
                    start: p,
                    end: p + 8,
                    bytes: hw,
                });
            }
        }
    }
    patches.sort_by_key(|p| std::cmp::Reverse(p.start));
    let mut body = b;
    let mut floor = usize::MAX;
    for p in patches {
        if p.end > floor {
            return Err("Internal error: overlapping BarTender edits".into());
        }
        body.splice(p.start..p.end, p.bytes);
        floor = p.start;
    }
    container.body = body;
    if let Some(preview) = preview_png(edited, font, container.previews.first()) {
        container.previews[0] = preview;
    }
    let bytes = container.to_bytes()?;
    // Never hand back a document this reader cannot read again.
    read(&bytes, &edited.name, font)
        .map_err(|e| format!("Saved document failed verification: {e}"))?;
    Ok(bytes)
}

fn replace_attr(xml: &str, attr: &str, value: &str) -> String {
    let key = format!(" {attr}=\"");
    let Some(start) = xml.find(&key).map(|i| i + key.len()) else {
        return xml.to_string();
    };
    let Some(len) = xml[start..].find('"') else {
        return xml.to_string();
    };
    format!("{}{}{}", &xml[..start], value, &xml[start + len..])
}

/// Square thumbnail in BarTender's style: the label centred on grey.
fn preview_png(project: &Project, font: &LabelFont, old: Option<&Vec<u8>>) -> Option<Vec<u8>> {
    let side = old
        .and_then(|png| png.get(16..20))
        .map(|s| u32::from_be_bytes(s.try_into().unwrap()))
        .filter(|s| (64..=4096).contains(s))?;
    let longest = project.width.max(project.height);
    let dpi = (side as f32 * 0.92 / longest * 25.4).clamp(72., 600.);
    let label =
        crate::render::render_row(project, Calibration::default(), dpi, font, false, 0).ok()?;
    let mut canvas = image::RgbaImage::from_pixel(side, side, image::Rgba([112, 112, 112, 255]));
    let (lw, lh) = (label.width().min(side), label.height().min(side));
    image::imageops::overlay(
        &mut canvas,
        &label,
        ((side - lw) / 2) as i64,
        ((side - lh) / 2) as i64,
    );
    let mut out = std::io::Cursor::new(Vec::new());
    canvas.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// The BarTender samples (private fixtures); empty in a public-only checkout.
    fn fixtures() -> Vec<(String, PathBuf)> {
        let Some(dir) = crate::fixtures::dir().map(|d| d.join("btw")) else {
            eprintln!("skipped: no BarTender samples in this checkout (see src/fixtures.rs)");
            return Vec::new();
        };
        let mut out: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "btw"))
            .map(|p| (p.file_stem().unwrap().to_string_lossy().into_owned(), p))
            .collect();
        out.sort();
        out
    }
    fn reference(name: &str) -> Option<serde_json::Value> {
        let path = crate::fixtures::dir()?
            .join("btw-reference")
            .join(name)
            .join("inspection.json");
        let text = std::fs::read_to_string(path).ok()?;
        serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
    }

    #[test]
    fn every_sample_parses_and_matches_bartender_object_model() {
        let samples = fixtures();
        if samples.is_empty() {
            return; // A public checkout has no BarTender samples (said by fixtures()).
        }
        let font = crate::render::load_font().unwrap();
        let mut checked = 0;
        for (name, path) in samples {
            let project = load(&path, &font).unwrap_or_else(|e| panic!("{name}: {e}"));
            let Some(reference) = reference(&name) else {
                continue;
            };
            let width = reference["width"].as_f64().unwrap() as f32;
            let height = reference["height"].as_f64().unwrap() as f32;
            assert!(
                (project.width - width).abs() < 0.1,
                "{name} width {} vs {width}",
                project.width
            );
            assert!((project.height - height).abs() < 0.1, "{name} height");
            let objects = reference["objects"].as_array().unwrap();
            assert_eq!(project.elements.len(), objects.len(), "{name} object count");
            for o in objects {
                let oname = o["name"].as_str().unwrap();
                let e = project
                    .elements
                    .iter()
                    .find(|e| e.name == oname)
                    .unwrap_or_else(|| panic!("{name}: missing {oname}"));
                // BarTender reports the reference point; compare against ours.
                let (fx, fy) = e.anchor.fractions();
                let rx = e.x + fx * e.width;
                let ry = e.y + fy * e.height;
                let gx = o["x"].as_f64().unwrap() as f32;
                let gy = o["y"].as_f64().unwrap() as f32;
                assert!(
                    (rx - gx).abs() < 0.15 && (ry - gy).abs() < 0.15,
                    "{name}/{oname}: ({rx:.2},{ry:.2}) vs ({gx:.2},{gy:.2})"
                );
                let value = o["value"]
                    .as_str()
                    .unwrap()
                    .replace("\r\n", "\n")
                    .replace('\r', "\n");
                if matches!(e.kind, Kind::Text | Kind::Qr | Kind::Barcode) {
                    assert_eq!(e.content, value, "{name}/{oname} value");
                }
                checked += 1;
            }
        }
        assert!(checked >= 170, "only {checked} objects checked");
    }

    #[test]
    fn container_roundtrip_is_lossless_for_the_archive() {
        let font = crate::render::load_font().unwrap();
        for (name, path) in fixtures() {
            let data = std::fs::read(&path).unwrap();
            let c = Container::parse(&data).unwrap_or_else(|e| panic!("{name}: {e}"));
            let again = Container::parse(&c.to_bytes().unwrap()).unwrap();
            assert_eq!(c.body, again.body, "{name}");
            assert_eq!(c.previews, again.previews, "{name}");
            let _ = &font;
        }
    }

    #[test]
    fn native_save_patches_values_positions_and_fonts() {
        let font = crate::render::load_font().unwrap();
        let Some(path) = crate::fixtures::path("btw/X1 YW MRP 60x40.btw") else { return };
        let data = std::fs::read(&path).unwrap();
        let mut project = read(&data, "X1", &font).unwrap();
        let text = project
            .elements
            .iter_mut()
            .find(|e| e.name == "Text 5")
            .unwrap();
        text.content = "X1 Plus Max — édition".into();
        text.x += 1.;
        text.font_mm *= 1.25;
        let barcode = project
            .elements
            .iter_mut()
            .find(|e| e.name == "Barcode 1")
            .unwrap();
        barcode.content = "LMX1PRO42".into();
        barcode.y += 0.5;
        let table = project
            .elements
            .iter_mut()
            .find(|e| e.kind == Kind::Table)
            .unwrap();
        table.x -= 0.5;
        let saved = save(&data, &project, &font).unwrap();
        let reread = read(&saved, "X1", &font).unwrap();
        let t = reread.elements.iter().find(|e| e.name == "Text 5").unwrap();
        assert_eq!(t.content, "X1 Plus Max — édition");
        let original_t = project
            .elements
            .iter()
            .find(|e| e.name == "Text 5")
            .unwrap();
        assert!((t.x - original_t.x).abs() < 0.05);
        assert!((t.font_mm - original_t.font_mm).abs() < 0.05);
        let bc = reread
            .elements
            .iter()
            .find(|e| e.name == "Barcode 1")
            .unwrap();
        assert_eq!(bc.content, "LMX1PRO42");
        let tb = reread
            .elements
            .iter()
            .find(|e| e.kind == Kind::Table)
            .unwrap();
        let orig_tb = project
            .elements
            .iter()
            .find(|e| e.kind == Kind::Table)
            .unwrap();
        assert!((tb.x - orig_tb.x).abs() < 0.05);
        // Untouched objects survive unchanged.
        assert_eq!(reread.elements.len(), project.elements.len());
    }

    #[test]
    fn structural_edits_are_refused_not_corrupted() {
        let font = crate::render::load_font().unwrap();
        let Some(path) = crate::fixtures::path("btw/Yellow-Yellow.btw") else { return };
        let data = std::fs::read(&path).unwrap();
        let mut project = read(&data, "Y", &font).unwrap();
        project
            .elements
            .push(Element::new(Kind::Text, "new", 1., 1., 5., 3.));
        assert!(save(&data, &project, &font)
            .unwrap_err()
            .contains("new object"));
        project.elements.pop();
        project.elements.remove(0);
        assert!(save(&data, &project, &font)
            .unwrap_err()
            .contains("deleted object"));
    }

    #[test]
    fn cstring_encoding_roundtrips_long_values() {
        let long = "x".repeat(300);
        let enc = encode_wstr(&long);
        assert_eq!(wstr(&enc, 0).unwrap().0, long);
        let enc = encode_astr(&long);
        assert_eq!(astr(&enc, 0).unwrap().0, long);
    }
}
