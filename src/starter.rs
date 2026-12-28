//! Labels that start from a spreadsheet, for the PC and the phone: its columns laid out as
//! text, with one of them as a barcode if wanted.
use crate::{
    data::DataSource,
    model::{BarcodeFormat, Element, Kind, Project, VAlign},
};

/// Clear space left and right of a barcode `w` mm wide with its margins: scanners need ten
/// bars' width on each side.
fn clear_space(content: &str, w: f32) -> f32 {
    let bars = crate::render::barcode_modules(&BarcodeFormat::Code128, content).map_or(100., |n| n as f32);
    (w * 10. / (bars + 20.)).clamp(1.5, w / 4.)
}

/// Adds a text for each column of the label's data, stacked, and the column `barcode` as a
/// Code 128 with its text along the bottom. The copies column is not printed.
pub fn data_fields(p: &mut Project, barcode: Option<&str>) -> Result<(), String> {
    let Some(source) = p.data.clone() else { return Err("Attach data first".into()) };
    let code = barcode.filter(|c| source.headers.iter().any(|h| h == c));
    // Every code gets the same width, so the shortest has the widest bars: it sets the
    // margins, ten bars on each side.
    let column = code.and_then(|c| source.headers.iter().position(|h| h == c));
    let codes: Vec<&str> = column.map(|i| source.rows.iter().filter_map(|r| r.get(i)).map(|v| v.as_str()).filter(|v| !v.trim().is_empty()).collect()).unwrap_or_default();
    let headers: Vec<&String> = source.headers.iter().filter(|h| Some(*h) != p.copies_column.as_ref() && Some(h.as_str()) != code).take(8).collect();
    let (w, h) = (p.grid.cell(p.width, p.height, 0).width, p.height);
    // With a barcode, the text gets the top 58% and the barcode the rest.
    let text_h = if code.is_some() { h * 0.58 } else { h };
    let row = ((text_h - 2.) / headers.len().max(1) as f32).clamp(2., 8.);
    let side = codes.iter().map(|v| clear_space(v, w)).fold(if codes.is_empty() { clear_space("", w) } else { 0. }, f32::max);
    for (i, header) in headers.iter().enumerate() {
        let mut e = Element::new(Kind::Text, format!("{{{{{header}}}}}"), 1.5, 1. + i as f32 * row, (w - 3.).max(2.), row * 0.9);
        e.font_mm = (row * 0.68).clamp(1.4, 6.);
        e.style.valign = VAlign::Middle;
        e.style.bold = i == 0;
        p.elements.push(e);
    }
    if let Some(code) = code {
        let top = 1. + headers.len() as f32 * row + 0.5;
        let mut e = Element::new(Kind::Barcode, format!("{{{{{code}}}}}"), side, top, (w - 2. * side).max(4.), (h - top - 1.).max(4.));
        e.human_readable = true;
        e.font_mm = ((h - top) * 0.16).clamp(1.6, 3.);
        p.elements.push(e);
    }
    Ok(())
}

/// The column that is probably the barcode, and the one that is probably the number of copies.
pub fn guesses(headers: &[String]) -> (Option<String>, Option<String>) {
    let code = headers.iter().find(|h| {
        let h = h.to_lowercase();
        ["code", "sku", "barcode", "ean", "upc", "gtin", "item no"].iter().any(|w| h.contains(w))
    });
    let copies = headers.iter().find(|h| ["qty", "quantity", "copies", "count"].contains(&h.to_lowercase().trim()));
    (code.cloned(), copies.cloned())
}

/// Only the chosen columns of a sheet, and the one that holds the number of copies.
pub fn keep_columns(source: &mut DataSource, keep: &[String], copies: Option<&str>) -> Result<(), String> {
    let at: Vec<usize> = source.headers.iter().enumerate().filter(|(_, h)| keep.contains(h) || Some(h.as_str()) == copies).map(|(i, _)| i).collect();
    if at.is_empty() {
        return Err("Choose at least one column".into());
    }
    source.headers = at.iter().map(|i| source.headers[*i].clone()).collect();
    source.exact.retain(|e| source.headers.contains(&e.column));
    source.rows = source.rows.iter().map(|r| at.iter().map(|i| r.get(*i).cloned().unwrap_or_default()).collect()).collect();
    source.validate()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A barcode made from a sheet keeps ten bars clear on both sides.
    #[test]
    fn scanners_get_their_clear_space() {
        for code in ["12", "8901234567890"] {
            let side = clear_space(code, 50.);
            let bars = crate::render::barcode_modules(&BarcodeFormat::Code128, code).unwrap() as f32;
            assert!(side >= (50. - 2. * side) / bars * 10. - 0.01, "{code}: {side}");
        }
    }
}
