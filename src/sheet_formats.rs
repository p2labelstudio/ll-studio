//! The number format of each cell in an `.xlsx` workbook. calamine reads the values; the
//! formats say how the sheet shows them (dates, decimals, leading zeros).
use crate::numfmt;
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Seek};

/// Parts of the workbook larger than this are not style or index files.
const MAX_PART: u64 = 32_000_000;

pub struct Formats {
    /// Format pattern of each cell style; `None` is General.
    styles: Vec<Option<String>>,
    /// Style of the cells it changes, by (row, column) from 0.
    cells: HashMap<(u32, u32), u32>,
    pub epoch_1904: bool,
}

impl Formats {
    pub fn of(&self, row: u32, column: u32) -> Option<&str> {
        let style = self.cells.get(&(row, column))?;
        self.styles.get(*style as usize)?.as_deref()
    }
}

fn attribute(e: &BytesStart, name: &[u8]) -> Option<String> {
    let a = e.attributes().flatten().find(|a| a.key.local_name().as_ref() == name)?;
    let raw = std::str::from_utf8(&a.value).ok()?;
    quick_xml::escape::unescape(raw).ok().map(|v| v.into_owned())
}

/// Calls `f` for every opening tag, with its local name. `f` returns false to stop.
fn tags(reader: impl BufRead, mut f: impl FnMut(&[u8], &BytesStart) -> bool) -> Option<()> {
    let mut xml = Reader::from_reader(reader);
    let mut buffer = Vec::new();
    loop {
        match xml.read_event_into(&mut buffer).ok()? {
            Event::Start(e) | Event::Empty(e) => {
                if !f(e.local_name().as_ref(), &e) {
                    return Some(());
                }
            }
            Event::Eof => return Some(()),
            _ => {}
        }
        buffer.clear();
    }
}

/// "BC12" as (row, column) from 0.
fn position(reference: &str) -> Option<(u32, u32)> {
    let split = reference.find(|c: char| c.is_ascii_digit())?;
    let mut column = 0u32;
    for c in reference[..split].bytes() {
        column = column.checked_mul(26)?.checked_add(u32::from(c.to_ascii_uppercase().checked_sub(b'A')?) + 1)?;
    }
    Some((reference[split..].parse::<u32>().ok()?.checked_sub(1)?, column.checked_sub(1)?))
}

/// A part of the file named from `xl/workbook.xml`: "/xl/…" is from the top, else beside it.
fn part(target: &str) -> String {
    let full = target.strip_prefix('/').map_or_else(|| format!("xl/{target}"), str::to_string);
    let mut path: Vec<&str> = Vec::new();
    for step in full.split('/') {
        match step {
            "." | "" => {}
            ".." => {
                path.pop();
            }
            name => path.push(name),
        }
    }
    path.join("/")
}

/// The formats on worksheet `name`, down to row `last_row`. `None` when the file is not an
/// `.xlsx` or its styles cannot be read; values then show without a format.
pub fn read(file: impl Read + Seek, name: &str, last_row: u32) -> Option<Formats> {
    let mut zip = zip::ZipArchive::new(file).ok()?;
    let (mut relation, mut epoch_1904) = (None, false);
    tags(BufReader::new(zip.by_name("xl/workbook.xml").ok()?.take(MAX_PART)), |tag, e| {
        match tag {
            b"workbookPr" => epoch_1904 = matches!(attribute(e, b"date1904").as_deref(), Some("1" | "true")),
            b"sheet" if attribute(e, b"name").as_deref() == Some(name) => relation = attribute(e, b"id"),
            _ => {}
        }
        true
    })?;
    let relation = relation?;
    let mut target = None;
    tags(BufReader::new(zip.by_name("xl/_rels/workbook.xml.rels").ok()?.take(MAX_PART)), |tag, e| {
        if tag == b"Relationship" && attribute(e, b"Id").as_deref() == Some(&relation) {
            target = attribute(e, b"Target");
        }
        true
    })?;
    let target = target?;
    let sheet = part(&target);

    let mut custom: HashMap<u32, String> = HashMap::new();
    let mut ids: Vec<u32> = Vec::new();
    let mut in_cell_styles = false;
    let number = |e: &BytesStart, name: &[u8]| attribute(e, name).and_then(|v| v.parse::<u32>().ok());
    tags(BufReader::new(zip.by_name("xl/styles.xml").ok()?.take(MAX_PART)), |tag, e| {
        match tag {
            b"numFmt" => {
                if let (Some(id), Some(code)) = (number(e, b"numFmtId"), attribute(e, b"formatCode")) {
                    custom.insert(id, code);
                }
            }
            b"cellXfs" => in_cell_styles = true,
            b"cellStyles" | b"dxfs" | b"cellStyleXfs" => in_cell_styles = false,
            b"xf" if in_cell_styles => ids.push(number(e, b"numFmtId").unwrap_or(0)),
            _ => {}
        }
        true
    })?;
    let styles: Vec<Option<String>> = ids
        .iter()
        .map(|id| custom.get(id).cloned().or_else(|| numfmt::builtin(*id)).filter(|f| !f.eq_ignore_ascii_case("general")))
        .collect();
    let changes_text: Vec<bool> = styles.iter().map(|s| s.as_deref().is_some_and(|f| numfmt::text("x", f) != "x")).collect();

    let mut cells = HashMap::new();
    tags(BufReader::new(zip.by_name(&sheet).ok()?), |tag, e| {
        if tag != b"c" {
            return true;
        }
        let Some(at) = attribute(e, b"r").as_deref().and_then(position) else { return true };
        if at.0 > last_row {
            return false;
        }
        let kind = attribute(e, b"t");
        let changes = |s: &u32| match kind.as_deref() {
            None | Some("n") => styles.get(*s as usize).is_some_and(Option::is_some),
            Some("s" | "str" | "inlineStr") => changes_text.get(*s as usize) == Some(&true),
            _ => false,
        };
        if let Some(style) = number(e, b"s").filter(changes) {
            cells.insert(at, style);
        }
        true
    })?;
    Some(Formats { styles, cells, epoch_1904 })
}

#[cfg(test)]
mod tests {
    #[test]
    fn sheet_paths() {
        for target in ["worksheets/sheet1.xml", "/xl/worksheets/sheet1.xml", "./worksheets/sheet1.xml", "../xl/worksheets/sheet1.xml"] {
            assert_eq!(super::part(target), "xl/worksheets/sheet1.xml");
        }
    }

    #[test]
    fn cell_references() {
        assert_eq!(super::position("A1"), Some((0, 0)));
        assert_eq!(super::position("BC12"), Some((11, 54)));
        assert_eq!(super::position("12"), None);
    }
}
