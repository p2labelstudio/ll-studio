use calamine::{open_workbook_auto, Reader};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct DataSource {
    #[serde(default)]
    pub source_rows: Vec<usize>,
    pub name: String,
    pub sheet: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}
impl DataSource {
    pub fn count(&self) -> usize {
        self.rows.len()
    }
    pub fn validate(&self) -> Result<(), String> {
        if !self.source_rows.is_empty() && self.source_rows.len() != self.rows.len() {
            return Err("Record mapping must match data rows".into());
        }
        if self.headers.is_empty()
            || self.headers.len() > 100
            || self.rows.is_empty()
            || self.rows.len() > 10_000
        {
            return Err("Data must contain 1–100 columns and 1–10,000 rows".into());
        }
        if self.headers.iter().enumerate().any(|(i, h)| {
            h.is_empty() || h.contains("{{") || h.contains("}}") || self.headers[..i].contains(h)
        }) {
            return Err("Data headers must be unique and nonempty".into());
        }
        if self.rows.iter().any(|r| r.len() != self.headers.len()) {
            return Err("Data rows must match the header width".into());
        }
        Ok(())
    }
    pub fn resolve(&self, template: &str, row: usize) -> Result<String, String> {
        resolve_template(template, Some(self), row)
    }
}

/// Date for a `{{date…}}` macro: `date`, `date+90d`, `date-1y` (units d, w, m, y).
fn macro_date(spec: &str) -> Result<chrono::NaiveDateTime, String> {
    let now = chrono::Local::now().naive_local();
    let Some(offset) = spec.strip_prefix(['+', '-']) else {
        return Ok(now);
    };
    let negative = spec.starts_with('-');
    let (amount, unit) = offset.split_at(offset.len().saturating_sub(1));
    let n: u32 = amount
        .parse()
        .map_err(|_| format!("Date offset “{spec}” should look like +30d, +2w, +6m or -1y"))?;
    let shifted = match unit {
        "d" | "w" => {
            let days = chrono::Duration::days(i64::from(n) * if unit == "w" { 7 } else { 1 });
            Some(if negative { now - days } else { now + days })
        }
        "m" | "y" => {
            let months = chrono::Months::new(n * if unit == "y" { 12 } else { 1 });
            if negative {
                now.checked_sub_months(months)
            } else {
                now.checked_add_months(months)
            }
        }
        _ => None,
    };
    shifted.ok_or_else(|| format!("Date offset “{spec}” should use d, w, m or y"))
}

fn format_time(t: chrono::NaiveDateTime, format: &str) -> Result<String, String> {
    use std::fmt::Write;
    let mut out = String::new();
    write!(out, "{}", t.format(format)).map_err(|_| format!("Invalid date format “{format}”"))?;
    Ok(out)
}

/// Value of a `{{count:kind,start,step,width,pad,chars}}` counter on label `n` (from 0).
///
/// Kinds: `n` numbers, `d` decimals, `a` letters (A…Z, AA, AB like spreadsheet columns),
/// `x` hexadecimal, `m` digits and letters at a fixed length (00A, 00B), `c` the
/// characters in `chars`. `step` may be negative to count down; `width` and `pad` fill
/// short values on the left (width 3, pad 0: 7 becomes 007). Only `kind` and `start`
/// are required.
pub fn counter(spec: &str, n: i128) -> Result<String, String> {
    let bad = || "Counter fields look like {{count:n,1,1}}; see Serial settings".to_string();
    let mut parts = spec.splitn(6, ',');
    let kind = parts.next().unwrap_or("").trim();
    let start = parts.next().ok_or_else(bad)?.trim();
    let step = parts
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("1");
    let width: usize = parts
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map_or(Ok(0), |w| w.parse().map_err(|_| bad()))?;
    let pad = parts.next().and_then(|p| p.chars().next()).unwrap_or('0');
    let chars = parts.next().unwrap_or("");
    let padded = |text: String| {
        let short = width.saturating_sub(text.chars().count());
        format!("{}{text}", pad.to_string().repeat(short))
    };
    if kind == "d" {
        let decimals = |t: &str| t.split_once('.').map_or(0, |(_, f)| f.len());
        let places = decimals(start).max(decimals(step)).min(6);
        let (a, b): (f64, f64) = (
            start.parse().map_err(|_| bad())?,
            step.parse().map_err(|_| bad())?,
        );
        return Ok(padded(format!("{:.*}", places, a + b * n as f64)));
    }
    let step: i128 = step.parse().map_err(|_| bad())?;
    let digits: Vec<char> = match kind {
        "n" => "0123456789".chars().collect(),
        "x" => "0123456789ABCDEF".chars().collect(),
        "m" => "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ".chars().collect(),
        "a" => ('A'..='Z').collect(),
        "c" if chars.chars().count() >= 2 => chars.chars().collect(),
        _ => return Err(bad()),
    };
    let base = digits.len() as i128;
    // Letters count like spreadsheet columns (after Z comes AA): there is no zero digit.
    let bijective = kind == "a";
    let mut value: i128 = 0;
    for c in start.chars() {
        let c = if kind == "c" {
            c
        } else {
            c.to_ascii_uppercase()
        };
        let place = digits
            .iter()
            .position(|d| *d == c)
            .ok_or_else(|| format!("“{start}” does not fit this counter type"))?
            as i128;
        value = value
            .checked_mul(base)
            .and_then(|v| v.checked_add(place + i128::from(bijective)))
            .ok_or_else(bad)?;
    }
    value = (value + step * n).max(i128::from(bijective));
    let mut out = Vec::new();
    while value > 0 {
        if bijective {
            value -= 1;
        }
        out.push(digits[(value % base) as usize]);
        value /= base;
    }
    if out.is_empty() {
        out.push(digits[0]);
    }
    let text: String = out.into_iter().rev().collect();
    // A start written with leading zeros (007), and the mixed kind, keep their length.
    let leading_zero = start.chars().count() > 1 && start.starts_with(digits[0]);
    let keep = if kind == "m" || (!bijective && leading_zero) {
        start.chars().count()
    } else {
        0
    };
    let short = keep.saturating_sub(text.chars().count());
    Ok(padded(format!(
        "{}{text}",
        digits[0].to_string().repeat(short)
    )))
}

/// Expands `{{…}}` fields in object content.
///
/// * `{{Column}}` – value from the data record
/// * `{{#}}` – record (label) number
/// * `{{serial:0001}}` / `{{serial:0010/10}}` – padded counter with optional step
/// * `{{date}}`, `{{date:%d.%m.%Y}}`, `{{date+90d}}`, `{{date+6m:%m/%y}}` – dates
/// * `{{time}}`, `{{time:%H:%M:%S}}` – current time
/// * `{{ask:Batch number}}`, `{{ask:Batch number=A12}}` – asked for when printing (see
///   [`asks`] and [`answer_asks`]); on screen it shows its default or its name
pub fn resolve_template(
    template: &str,
    data: Option<&DataSource>,
    row: usize,
) -> Result<String, String> {
    let values = match data {
        Some(d) => Some(d.rows.get(row).ok_or("Data row is out of range")?),
        None => None,
    };
    let source_row = data
        .and_then(|d| d.source_rows.get(row).copied())
        .unwrap_or(row);
    let mut out = String::new();
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        rest = &rest[start + 2..];
        let end = rest
            .find("}}")
            .ok_or("Unclosed {{data field}} in object content")?;
        let key = rest[..end].trim();
        let value = if let Some(spec) = key.strip_prefix("ask:") {
            let (name, default) = spec.split_once('=').unwrap_or((spec, ""));
            if default.is_empty() { format!("[{}]", name.trim()) } else { default.to_string() }
        } else if key == "#" {
            (source_row + 1).to_string()
        } else if let Some(spec) = key.strip_prefix("serial:") {
            let (seed, step) = spec.split_once('/').unwrap_or((spec, "1"));
            let step: u64 = step
                .parse()
                .map_err(|_| "Use {{serial:0001}} or {{serial:0010/10}} for a counter")?;
            if seed.is_empty() || !seed.bytes().all(|b| b.is_ascii_digit()) {
                return Err("Use {{serial:0001}} for an incrementing number".into());
            }
            let start = seed.parse::<u64>().map_err(|e| e.to_string())?;
            format!(
                "{:0width$}",
                start + source_row as u64 * step,
                width = seed.len()
            )
        } else if let Some(spec) = key.strip_prefix("count:") {
            counter(spec, source_row as i128)?
        } else if key == "date"
            || key.starts_with("date:")
            || key.starts_with("date+")
            || key.starts_with("date-")
        {
            let body = &key[4..];
            let (offset, format) = body.split_once(':').unwrap_or((body, "%d.%m.%Y"));
            format_time(macro_date(offset)?, format)?
        } else if key == "time" || key.starts_with("time:") {
            let format = key.strip_prefix("time:").unwrap_or("%H:%M");
            format_time(chrono::Local::now().naive_local(), format)?
        } else {
            let (Some(data), Some(values)) = (data, values) else {
                return Err(format!("“{key}” is a data field; import data to fill it"));
            };
            let i = data
                .headers
                .iter()
                .position(|h| h == key)
                .ok_or_else(|| format!("Unknown data column: {key}"))?;
            values.get(i).cloned().unwrap_or_default()
        };
        out.push_str(&value);
        rest = &rest[end + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

#[cfg(test)]
mod counter_tests {
    use super::{counter, resolve_template};
    #[test]
    fn every_counter_type_counts() {
        let run = |spec: &str, n: i128| counter(spec, n).unwrap();
        assert_eq!(
            [run("n,1", 0), run("n,1", 9), run("n,007,5", 2)],
            ["1", "10", "017"]
        );
        assert_eq!([run("n,7,1,3", 0), run("n,7,1,4,*", 0)], ["007", "***7"]);
        assert_eq!(
            [run("n,10,-3", 2), run("n,2,-1", 5)],
            ["4", "0"],
            "counts down and stops at zero"
        );
        assert_eq!(
            [run("d,0.5,0.5", 0), run("d,0.5,0.5", 3), run("d,1,0.25", 2)],
            ["0.5", "2.0", "1.50"]
        );
        assert_eq!(
            [
                run("a,A", 25),
                run("a,A", 26),
                run("a,Z", 2),
                run("a,AZ", 1)
            ],
            ["Z", "AA", "AB", "BA"]
        );
        assert_eq!(
            [run("x,9", 1), run("x,FE", 2), run("x,00F", 1)],
            ["A", "100", "010"]
        );
        assert_eq!(
            [run("m,009", 1), run("m,00Z", 1), run("m,00a", 1)],
            ["00A", "010", "00B"]
        );
        assert_eq!(
            [run("c,x,1,0,0,xyz", 1), run("c,z,1,0,0,xyz", 1)],
            ["y", "yx"]
        );
        assert!(
            counter("n,A", 0).is_err()
                && counter("q,1", 0).is_err()
                && counter("c,1,1,0,0,1", 0).is_err()
        );
        assert_eq!(
            resolve_template("SN-{{count:n,001}}-A", None, 4).unwrap(),
            "SN-005-A"
        );
    }
}
#[cfg(test)]
mod macro_tests {
    use super::resolve_template;
    #[test]
    fn macros_work_without_data() {
        assert_eq!(
            resolve_template("N{{#}}-{{serial:0010/10}}", None, 2).unwrap(),
            "N3-0030"
        );
        let today = chrono::Local::now().format("%Y").to_string();
        assert_eq!(resolve_template("{{date:%Y}}", None, 0).unwrap(), today);
        let next = resolve_template("{{date+1y:%Y}}", None, 0).unwrap();
        assert_eq!(
            next.parse::<i32>().unwrap(),
            today.parse::<i32>().unwrap() + 1
        );
        assert!(resolve_template("{{date+3q}}", None, 0).is_err());
        assert!(resolve_template("{{Code}}", None, 0)
            .unwrap_err()
            .contains("data field"));
    }
}
#[cfg(test)]
mod selected_record_tests {
    #[test]
    fn subset_preserves_source_record_and_serial_numbers() {
        let source = super::DataSource {
            source_rows: vec![8, 20],
            name: "selection".into(),
            sheet: "Data".into(),
            headers: vec!["Code".into()],
            rows: vec![vec!["A".into()], vec!["B".into()]],
        };
        assert_eq!(
            source
                .resolve("{{#}} / {{serial:0001}} / {{Code}}", 1)
                .unwrap(),
            "21 / 0021 / B"
        );
    }
}
fn table(
    name: String,
    sheet: String,
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
) -> Result<DataSource, String> {
    if headers.is_empty() || headers.len() > 100 || rows.len() > 10_000 {
        return Err("Data limit: 1–100 columns and up to 10,000 rows".into());
    }
    if headers
        .iter()
        .any(|h| h.trim().is_empty() || h.contains("{{") || h.contains("}}"))
    {
        return Err("Every column needs a nonempty header without braces".into());
    }
    if headers
        .iter()
        .enumerate()
        .any(|(i, h)| headers[..i].contains(h))
    {
        return Err("Column headers must be unique".into());
    }
    if rows.is_empty() {
        return Err("Data file has no rows below its header".into());
    }
    let source = DataSource {
        source_rows: Vec::new(),
        name,
        sheet,
        headers,
        rows,
    };
    source.validate()?;
    Ok(source)
}
fn read_csv(path: &Path) -> Result<DataSource, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    parse_csv_bytes(
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
        &bytes,
    )
}
pub fn parse_csv_bytes(name: String, bytes: &[u8]) -> Result<DataSource, String> {
    if bytes.len() > 32_000_000 {
        return Err("Data file exceeds 32 MB".into());
    }
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let first = String::from_utf8_lossy(bytes)
        .lines()
        .next()
        .unwrap_or("")
        .to_owned();
    let tab = first.contains('\t') && !first.contains(',');
    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(if tab { b'\t' } else { b',' })
        .flexible(false)
        .from_reader(bytes);
    let headers = rdr
        .headers()
        .map_err(|e| e.to_string())?
        .iter()
        .map(|s| s.trim().to_owned())
        .collect::<Vec<_>>();
    let mut rows = vec![];
    for row in rdr.records() {
        let rec = row.map_err(|e| e.to_string())?;
        rows.push(rec.iter().map(str::to_owned).collect());
        if rows.len() > 10_000 {
            return Err("Data limit is 10,000 rows".into());
        }
    }
    table(name, "CSV / text".into(), headers, rows)
}
pub fn sheets(path: &Path) -> Result<Vec<String>, String> {
    if matches!(
        path.extension()
            .and_then(|s| s.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("csv" | "txt")
    ) {
        return Ok(vec!["CSV / text".into()]);
    }
    if std::fs::metadata(path).map_err(|e| e.to_string())?.len() > 100_000_000 {
        return Err("Workbook exceeds 100 MB".into());
    }
    let wb = open_workbook_auto(path).map_err(|e| e.to_string())?;
    Ok(wb.sheet_names())
}
pub fn load(path: &Path, sheet: usize) -> Result<DataSource, String> {
    if matches!(
        path.extension()
            .and_then(|s| s.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("csv" | "txt")
    ) {
        return read_csv(path);
    }
    if std::fs::metadata(path).map_err(|e| e.to_string())?.len() > 100_000_000 {
        return Err("Workbook exceeds 100 MB".into());
    }
    let mut wb = open_workbook_auto(path).map_err(|e| e.to_string())?;
    let name = wb
        .sheet_names()
        .get(sheet)
        .ok_or("Workbook sheet is out of range")?
        .clone();
    let range = wb.worksheet_range(&name).map_err(|e| e.to_string())?;
    let mut iter = range.rows();
    let headers = iter
        .next()
        .ok_or("Selected sheet is empty")?
        .iter()
        .map(|v| v.to_string().trim().to_owned())
        .collect::<Vec<_>>();
    let mut rows = vec![];
    for row in iter {
        rows.push(row.iter().map(ToString::to_string).collect());
        if rows.len() > 10_000 {
            return Err("Data limit is 10,000 rows".into());
        }
    }
    table(
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
        name,
        headers,
        rows,
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn merge_fields_and_serial() {
        let d = table(
            "test".into(),
            "csv".into(),
            vec!["Name".into()],
            vec![vec!["Ann".into()], vec!["Ben".into()]],
        )
        .unwrap();
        assert_eq!(
            d.resolve("{{Name}} {{#}} {{serial:0007}}", 1).unwrap(),
            "Ben 2 0008"
        );
        assert!(d.resolve("{{Missing}}", 0).is_err());
    }
    #[test]
    fn rejects_ambiguous_headers() {
        assert!(table(
            "x".into(),
            "x".into(),
            vec!["SKU".into(), "SKU".into()],
            vec![vec!["a".into(), "b".into()]]
        )
        .is_err());
    }
}

/// The questions a label asks when printing: `{{ask:Name}}` or `{{ask:Name=default}}` in any
/// object, each name once, in the order they appear, with its default.
pub fn asks(project: &crate::model::Project) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for e in &project.elements {
        let mut rest = e.content.as_str();
        while let Some(start) = rest.find("{{ask:") {
            rest = &rest[start + 6..];
            let Some(end) = rest.find("}}") else { break };
            let (name, default) = rest[..end].split_once('=').unwrap_or((&rest[..end], ""));
            let name = name.trim().to_string();
            if !name.is_empty() && !out.iter().any(|(n, _)| *n == name) {
                out.push((name, default.to_string()));
            }
            rest = &rest[end + 2..];
        }
    }
    out
}

/// The label with the answers in place of its `{{ask:…}}` fields (a missing answer keeps
/// the default).
pub fn answer_asks(project: &crate::model::Project, answers: &std::collections::BTreeMap<String, String>) -> crate::model::Project {
    let mut p = project.clone();
    for e in &mut p.elements {
        if !e.content.contains("{{ask:") {
            continue;
        }
        let mut out = String::new();
        let mut rest = e.content.as_str();
        while let Some(start) = rest.find("{{ask:") {
            out.push_str(&rest[..start]);
            let after = &rest[start + 6..];
            let Some(end) = after.find("}}") else {
                out.push_str(&rest[start..]);
                rest = "";
                break;
            };
            let (name, default) = after[..end].split_once('=').unwrap_or((&after[..end], ""));
            out.push_str(answers.get(name.trim()).map(String::as_str).unwrap_or(default));
            rest = &after[end + 2..];
        }
        out.push_str(rest);
        e.content = out;
    }
    p
}

#[cfg(test)]
mod ask_tests {
    use super::*;
    use crate::model::{Element, Kind, Project};

    #[test]
    fn asks_are_listed_answered_and_shown() {
        let mut p = Project::default();
        p.elements = vec![
            Element::new(Kind::Text, "Batch {{ask:Batch=A1}} / {{ask:Weight}} kg", 0., 0., 10., 5.),
            Element::new(Kind::Barcode, "{{ask:Batch=A1}}", 0., 6., 10., 5.),
        ];
        assert_eq!(asks(&p), vec![("Batch".to_string(), "A1".to_string()), ("Weight".to_string(), String::new())]);
        let answered = answer_asks(&p, &[("Weight".to_string(), "2.5".to_string())].into_iter().collect());
        assert_eq!(answered.elements[0].content, "Batch A1 / 2.5 kg");
        assert_eq!(answered.elements[1].content, "A1");
        assert_eq!(resolve_template("{{ask:Weight}} kg", None, 0).unwrap(), "[Weight] kg");
    }
}
