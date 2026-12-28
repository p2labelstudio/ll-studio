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
    /// Numbers the sheet shows as another, whole one (2.5 formatted without decimals shows
    /// as 3), in the order of their rows. Labels print what the sheet shows; as a quantity
    /// it would be wrong without anybody seeing it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exact: Vec<Exact>,
}

/// The number behind a cell whose text is another one.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Exact {
    /// The record in the whole sheet, from 0.
    pub row: usize,
    pub column: String,
    pub shown: String,
    pub number: String,
}

impl DataSource {
    /// The number behind this cell, when the sheet shows another one.
    pub fn number_behind(&self, row: usize, column: usize) -> Option<&str> {
        let (cell, header) = (self.rows.get(row)?.get(column)?, self.headers.get(column)?);
        let row = self.source_rows.get(row).copied().unwrap_or(row);
        let first = self.exact.partition_point(|e| e.row < row);
        self.exact[first..].iter().take_while(|e| e.row == row).find(|e| e.column == *header && e.shown == *cell).map(|e| e.number.as_str())
    }

    /// The same numbers for a copy of the table without its empty rows, like a CSV file.
    pub fn exact_numbers(&self) -> Vec<Exact> {
        if self.exact.is_empty() {
            return Vec::new();
        }
        let filled = (0..self.rows.len()).filter(|r| self.rows[*r].iter().any(|v| !v.trim().is_empty()));
        filled
            .enumerate()
            .flat_map(|(row, r)| {
                (0..self.headers.len()).filter_map(move |c| {
                    let number = self.number_behind(r, c)?.to_string();
                    Some(Exact { row, column: self.headers[c].clone(), shown: self.rows[r][c].clone(), number })
                })
            })
            .collect()
    }

    /// Types a value into a cell: from now on it is what it says.
    pub fn set_cell(&mut self, row: usize, column: usize, value: String) {
        let record = self.source_rows.get(row).copied().unwrap_or(row);
        let header = self.headers[column].clone();
        self.exact.retain(|e| e.row != record || e.column != header);
        self.rows[row][column] = value;
    }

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
    let now = crate::clock::now().naive_local();
    let Some(offset) = spec.strip_prefix(['+', '-']) else {
        return Ok(now);
    };
    let negative = spec.starts_with('-');
    // The unit is the last character, in whatever script it was typed.
    let (amount, unit) = offset.split_at(offset.char_indices().next_back().map_or(0, |(at, _)| at));
    let n: u32 = amount
        .parse()
        .map_err(|_| format!("Date offset “{spec}” should look like +30d, +2w, +6m or -1y"))?;
    let shifted = match unit {
        "d" | "w" => {
            let days = chrono::Duration::days(i64::from(n) * if unit == "w" { 7 } else { 1 });
            if negative { now.checked_sub_signed(days) } else { now.checked_add_signed(days) }
        }
        "m" | "y" => {
            n.checked_mul(if unit == "y" { 12 } else { 1 }).map(chrono::Months::new).and_then(|months| {
                if negative {
                    now.checked_sub_months(months)
                } else {
                    now.checked_add_months(months)
                }
            })
        }
        _ => return Err(format!("Date offset “{spec}” should use d, w, m or y")),
    };
    // Four-digit years only: anything further is a slip of the finger.
    shifted
        .filter(|t| (1..=9999).contains(&chrono::Datelike::year(t)))
        .ok_or_else(|| format!("Date offset “{spec}” is too far away"))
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
    if width > 200 {
        return Err("A counter can be up to 200 characters wide".into());
    }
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
        let value = a + b * n as f64;
        if !value.is_finite() || value.abs() > 1e15 {
            return Err("This counter grows too large".into());
        }
        return Ok(padded(format!("{value:.places$}")));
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
    value = step.checked_mul(n).and_then(|by| value.checked_add(by)).ok_or_else(bad)?.max(i128::from(bijective));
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

/// A `{{count:…}}` or `{{serial:…}}` field in its parts, for editing without the code.
#[derive(Clone, Debug, PartialEq)]
pub struct Counter {
    /// What stands before and after the number.
    pub before: String,
    pub after: String,
    /// "n" numbers, "d" decimals, "a" letters, "x" hex, "m" letters and digits, "c" own characters.
    pub kind: String,
    pub first: String,
    pub step: String,
    pub width: usize,
    pub pad: char,
    pub chars: String,
}

impl Counter {
    /// The first counter in `content`.
    pub fn find(content: &str) -> Option<Self> {
        let (at, name) = ["{{count:", "{{serial:"].iter().filter_map(|name| content.find(name).map(|at| (at, *name))).min()?;
        let (spec, after) = content[at + name.len()..].split_once("}}")?;
        let mut c = Self { before: content[..at].into(), after: after.into(), kind: "n".into(), first: String::new(), step: "1".into(), width: 0, pad: '0', chars: String::new() };
        if name == "{{serial:" {
            let (first, step) = spec.split_once('/').unwrap_or((spec, "1"));
            (c.first, c.step) = (first.trim().into(), step.trim().into());
            return Some(c);
        }
        let mut parts = spec.splitn(6, ',');
        c.kind = parts.next()?.trim().into();
        c.first = parts.next()?.trim().into();
        c.step = parts.next().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("1").into();
        c.width = parts.next().and_then(|w| w.trim().parse().ok()).unwrap_or(0);
        c.pad = parts.next().and_then(|p| p.chars().next()).unwrap_or('0');
        c.chars = parts.next().unwrap_or("").into();
        Some(c)
    }

    /// The text with its field, as the label keeps it.
    pub fn content(&self) -> String {
        let spec = [self.kind.clone(), self.first.clone(), self.step.clone(), self.width.to_string(), self.pad.to_string(), self.chars.clone()].join(",");
        let plain = [",1,0,0,", ",0,0,"].iter().find_map(|end| spec.strip_suffix(end)).unwrap_or(spec.trim_end_matches(','));
        format!("{}{{{{count:{plain}}}}}{}", self.before, self.after)
    }
}

/// Whether a field is worked out by itself (counters, dates, questions) and so is not a
/// data column.
pub fn is_macro(field: &str) -> bool {
    let starts = |name: &str, next: &[char]| field.strip_prefix(name).is_some_and(|rest| rest.is_empty() || rest.starts_with(next));
    field == "#"
        || ["ask:", "serial:", "count:"].iter().any(|p| field.starts_with(p))
        || starts("date", &[':', '+', '-'])
        || starts("time", &[':'])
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
                step.checked_mul(source_row as u64)
                    .and_then(|by| start.checked_add(by))
                    .ok_or("This counter grows too large")?,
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
            format_time(crate::clock::now().naive_local(), format)?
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
    fn a_counter_can_be_taken_apart_and_put_together() {
        for (content, again) in [("SN {{count:n,001}}-A", "SN {{count:n,001}}-A"), ("{{count:n,5,2,3,*}}", "{{count:n,5,2,3,*}}"), ("{{count:c,a,1,0,0,abc}}", "{{count:c,a,1,0,0,abc}}"), ("X{{serial:0007/3}}", "X{{count:n,0007,3}}"), ("{{count:d,0.5,0.5}}", "{{count:d,0.5,0.5}}")] {
            let c = super::Counter::find(content).unwrap();
            assert_eq!(c.content(), again);
            for n in [0, 1, 7] {
                assert_eq!(resolve_template(content, None, n).unwrap(), resolve_template(&c.content(), None, n).unwrap(), "{content}");
            }
        }
        assert!(super::Counter::find("{{#}} {{date}}").is_none() && super::Counter::find("{{count:n").is_none());
    }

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
            exact: vec![],
        };
        assert_eq!(
            source
                .resolve("{{#}} / {{serial:0001}} / {{Code}}", 1)
                .unwrap(),
            "21 / 0021 / B"
        );
    }
}
/// A column's letters in a spreadsheet: A…Z, AA, AB…
fn column_letters(mut n: usize) -> String {
    let mut out = Vec::new();
    loop {
        out.push(b'A' + (n % 26) as u8);
        if n < 26 {
            break;
        }
        n = n / 26 - 1;
    }
    out.iter().rev().map(|b| *b as char).collect()
}

/// A name for column `i` that a placeholder can tell from the built-in ones: `{{date}}` is
/// today, so the sheet's own "date" becomes "Date".
fn column_name(headers: &[String], i: usize) -> String {
    let own = headers[i].trim();
    let mut plain = match own {
        "#" => "No.".to_string(),
        _ => own.replacen(':', " ", 1),
    };
    if let Some(first) = plain.chars().next() {
        plain = first.to_uppercase().chain(plain.chars().skip(1)).collect();
    }
    let taken = |name: &str| headers.iter().enumerate().any(|(k, h)| k != i && h.trim() == name);
    if !taken(&plain) {
        return plain;
    }
    (2..).map(|n| format!("{plain} {n}")).find(|name| !taken(name)).unwrap_or(plain)
}

fn table(name: String, sheet: String, first: usize, headers: Vec<String>, rows: Vec<Vec<String>>) -> Result<DataSource, String> {
    table_of_numbers(name, sheet, first, headers, rows, Vec::new())
}

/// `numbers` are the cells that show another number than they hold: row, column and the
/// number. Rows without anything in them must be gone already when there are any.
fn table_of_numbers(
    name: String,
    sheet: String,
    // The sheet's column the first header is in: columns without a name are called by letter.
    first: usize,
    mut headers: Vec<String>,
    mut rows: Vec<Vec<String>>,
    numbers: Vec<(usize, usize, f64)>,
) -> Result<DataSource, String> {
    // Rows with nothing in them would print blank labels.
    rows.retain(|r| r.iter().any(|v| !v.trim().is_empty()));
    // A column without a header is dropped when it is empty, else named by its letter.
    let keep: Vec<bool> = headers
        .iter()
        .enumerate()
        .map(|(i, h)| !h.trim().is_empty() || rows.iter().any(|r| r.get(i).is_some_and(|v| !v.trim().is_empty())))
        .collect();
    for (i, h) in headers.iter_mut().enumerate() {
        if h.trim().is_empty() {
            *h = format!("Column {}", column_letters(first + i));
        }
    }
    for i in 0..headers.len() {
        if is_macro(headers[i].trim()) {
            headers[i] = column_name(&headers, i);
        }
    }
    let exact = numbers
        .into_iter()
        .filter(|(_, c, _)| keep.get(*c) == Some(&true))
        .map(|(row, c, number)| Exact { row, column: headers[c].clone(), shown: rows[row][c].clone(), number: number.to_string() })
        .collect();
    if keep.contains(&false) {
        let kept = |row: Vec<String>| row.into_iter().zip(&keep).filter(|(_, k)| **k).map(|(v, _)| v).collect();
        headers = kept(headers);
        rows = rows.into_iter().map(kept).collect();
    }
    if headers.is_empty() || headers.len() > 100 || rows.len() > 10_000 {
        return Err("Data limit: 1–100 columns and up to 10,000 rows".into());
    }
    if headers.iter().any(|h| h.contains("{{") || h.contains("}}")) {
        return Err("Column names cannot contain {{ or }}".into());
    }
    if let Some(h) = headers.iter().enumerate().find(|(i, h)| headers[..*i].contains(h)).map(|(_, h)| h) {
        return Err(format!("Two columns are named “{h}”. Give each column its own name in the first row"));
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
        exact,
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
/// The encoding older programs on this computer save text in ("ANSI"), when a file is not
/// Unicode.
fn legacy_encoding() -> &'static encoding_rs::Encoding {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetACP() -> u32;
        }
        let label = match unsafe { GetACP() } {
            874 => "windows-874",
            932 => "shift_jis",
            936 => "gbk",
            949 => "euc-kr",
            950 => "big5",
            page @ 1250..=1258 => return encoding_rs::Encoding::for_label(format!("windows-{page}").as_bytes()).unwrap_or(encoding_rs::WINDOWS_1252),
            _ => "windows-1252",
        };
        encoding_rs::Encoding::for_label(label.as_bytes()).unwrap_or(encoding_rs::WINDOWS_1252)
    }
    #[cfg(not(windows))]
    encoding_rs::WINDOWS_1252
}

/// The text of a CSV file: UTF-8, UTF-16 ("Unicode text"), or the older encoding spreadsheets
/// still use for plain "CSV".
fn decode(bytes: &[u8]) -> String {
    if let Some((encoding, bom)) = encoding_rs::Encoding::for_bom(bytes) {
        return encoding.decode_without_bom_handling(&bytes[bom..]).0.into_owned();
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => legacy_encoding().decode_without_bom_handling(bytes).0.into_owned(),
    }
}

/// The character between values: the one that splits the first lines most evenly.
/// Spreadsheets use a semicolon where the comma is the decimal sign.
fn delimiter(text: &str) -> u8 {
    // One column: no separator at all, so a comma inside a value stays in it.
    let mut best = (0usize, 0usize, 0x1f);
    for d in [b',', b';', b'\t', b'|'] {
        let mut reader = csv::ReaderBuilder::new()
            .delimiter(d)
            .has_headers(false)
            .flexible(true)
            .from_reader(text.as_bytes());
        let widths: Vec<usize> = reader.records().take(20).map_while(Result::ok).map(|r| r.len()).collect();
        let first = widths.first().copied().unwrap_or(0);
        if first < 2 {
            continue;
        }
        let even = widths.iter().filter(|w| **w == first).count();
        if (even, first) > (best.0, best.1) {
            best = (even, first, d);
        }
    }
    best.2
}

pub fn parse_csv_bytes(name: String, bytes: &[u8]) -> Result<DataSource, String> {
    if bytes.len() > 32_000_000 {
        return Err("Data file exceeds 32 MB".into());
    }
    let text = decode(bytes).replace("\r\n", "\n");
    let mut text = text.as_str();
    // Excel's own hint for the separator: a first line "sep=;".
    let mut separator = None;
    let mut skipped = 0;
    if let Some(rest) = text.strip_prefix("sep=") {
        separator = rest.bytes().next().filter(|b| b.is_ascii() && !b"\r\n\"".contains(b));
        text = rest.split_once(['\n', '\r']).map_or("", |(_, body)| body);
        skipped = 1;
    }
    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(separator.unwrap_or_else(|| delimiter(text)))
        .flexible(true)
        .from_reader(text.as_bytes());
    let mut headers = rdr
        .headers()
        .map_err(|e| e.to_string())?
        .iter()
        .map(|s| s.trim().to_owned())
        .collect::<Vec<_>>();
    let mut rows: Vec<Vec<String>> = vec![];
    for row in rdr.records() {
        let rec = row.map_err(|e| e.to_string())?;
        let mut values: Vec<String> = rec.iter().map(str::to_owned).collect();
        while values.len() > headers.len() && values.last().is_some_and(|v| v.trim().is_empty()) {
            values.pop();
        }
        if values.len() > headers.len() {
            let line = skipped + rec.position().map_or(rows.len() as u64 + 2, |p| p.line());
            return Err(format!(
                "Line {line} has {} values but there are {} column names. Put quotes around values that contain the separator",
                values.len(),
                headers.len()
            ));
        }
        values.resize(headers.len(), String::new());
        if values.iter().all(|v| v.trim().is_empty()) {
            continue;
        }
        rows.push(values);
        if rows.len() > 10_000 {
            return Err("Data limit is 10,000 rows".into());
        }
    }
    // A separator at the end of the header line is not a column.
    while headers.last().is_some_and(String::is_empty) && rows.iter().all(|r| r.last().is_some_and(|v| v.trim().is_empty())) {
        headers.pop();
        rows.iter_mut().for_each(|r| {
            r.pop();
        });
    }
    table(name, "CSV / text".into(), 0, headers, rows)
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
/// A workbook cell as the sheet shows it. Without a known format (older `.xls`, `.ods`)
/// dates use this device's short date.
fn cell_text(v: &calamine::Data, format: Option<&str>, epoch_1904: bool) -> String {
    use crate::numfmt;
    use calamine::Data;
    match v {
        Data::Empty => String::new(),
        Data::String(s) => format.map_or_else(|| s.clone(), |f| numfmt::text(s, f)),
        Data::Bool(b) => if *b { "TRUE" } else { "FALSE" }.into(),
        Data::Int(n) => match format {
            Some(f) => numfmt::apply(*n as f64, f, epoch_1904),
            None => n.to_string(),
        },
        Data::Float(n) => numfmt::apply(*n, format.unwrap_or(""), epoch_1904),
        Data::DateTime(d) => {
            let value = d.as_f64();
            let guess = match () {
                _ if d.is_duration() => "[h]:mm:ss".to_string(),
                _ if value < 1. => "hh:mm".to_string(),
                _ if value.fract() > 1e-6 => format!("{} hh:mm", numfmt::short_date()),
                _ => numfmt::short_date(),
            };
            numfmt::apply(value, format.unwrap_or(&guess), epoch_1904)
        }
        Data::DateTimeIso(text) => iso_text(text),
        other => other.to_string(),
    }
}

/// An `.ods` date ("2027-03-31" or "2027-03-31T10:30:00") in this device's short date.
fn iso_text(text: &str) -> String {
    let (day, time) = text.split_once('T').map_or((text, None), |(d, t)| (d, Some(t)));
    let Ok(day) = chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d") else { return text.to_string() };
    let Some(epoch) = chrono::NaiveDate::from_ymd_opt(1899, 12, 30) else { return text.to_string() };
    let shown = crate::numfmt::apply((day - epoch).num_days() as f64, &crate::numfmt::short_date(), false);
    match time.and_then(|t| t.get(..5)).filter(|t| *t != "00:00") {
        Some(t) => format!("{shown} {t}"),
        None => shown,
    }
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
    let (top, left) = range.start().unwrap_or((0, 0));
    let bottom = range.end().map_or(top, |(row, _)| row).min(top.saturating_add(200_000));
    let formats = std::fs::File::open(path)
        .ok()
        .and_then(|f| crate::sheet_formats::read(std::io::BufReader::new(f), &name, bottom));
    let shown = |row: usize, column: usize, v: &calamine::Data| {
        let format = formats.as_ref().and_then(|f| f.of(top + row as u32, left + column as u32));
        cell_text(v, format, formats.as_ref().is_some_and(|f| f.epoch_1904))
    };
    let mut iter = range.rows().enumerate();
    let headers = iter
        .next()
        .ok_or("Selected sheet is empty")?
        .1
        .iter()
        .enumerate()
        .map(|(c, v)| shown(0, c, v).trim().to_owned())
        .collect::<Vec<_>>();
    let mut rows: Vec<Vec<String>> = vec![];
    let mut numbers = Vec::new();
    for (r, row) in iter {
        let values: Vec<String> = row.iter().enumerate().map(|(c, v)| shown(r, c, v)).collect();
        if values.iter().all(|v| v.trim().is_empty()) {
            continue;
        }
        for (c, (cell, shown)) in row.iter().zip(&values).enumerate() {
            if let calamine::Data::Int(_) | calamine::Data::Float(_) = cell {
                let number = calamine::DataType::as_f64(cell).unwrap_or_default();
                if crate::model::quantity(shown).is_some_and(|q| (f64::from(q) - number).abs() > 1e-6) {
                    numbers.push((rows.len(), c, number));
                }
            }
        }
        rows.push(values);
        if rows.len() > 10_000 {
            return Err("Data limit is 10,000 rows".into());
        }
    }
    table_of_numbers(
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
        name,
        left as usize,
        headers,
        rows,
        numbers,
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    /// A quantity of 2.5 in a cell formatted without decimals shows as 3, one of 0.4 as 0.
    #[test]
    fn a_number_hidden_by_its_format_is_no_quantity() {
        use std::io::Write;
        let path = std::env::temp_dir().join(format!("ll-hidden-{}.xlsx", std::process::id()));
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        let cell = |at: &str, n: &str| format!(r#"<c r="{at}" s="1"><v>{n}</v></c>"#);
        let text = |at: &str, s: &str| format!(r#"<c r="{at}" t="inlineStr"><is><t>{s}</t></is></c>"#);
        let rows = [
            text("A1", "Name") + &text("C1", "Qty"),
            text("A2", "Tea") + &cell("C2", "3"),
            text("A3", "Salt") + &cell("C3", "2.5"),
            text("A4", "Rice") + &cell("C4", "0.4"),
        ];
        let sheet = rows.iter().enumerate().map(|(i, r)| format!(r#"<row r="{}">{r}</row>"#, i + 1)).collect::<String>();
        for (name, xml) in [
            ("[Content_Types].xml", r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/></Types>"#.to_string()),
            ("_rels/.rels", r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#.into()),
            ("xl/workbook.xml", r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Stock" sheetId="1" r:id="rId1"/></sheets></workbook>"#.into()),
            ("xl/_rels/workbook.xml.rels", r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#.into()),
            ("xl/styles.xml", r#"<?xml version="1.0"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><cellXfs count="2"><xf numFmtId="0"/><xf numFmtId="1" applyNumberFormat="1"/></cellXfs></styleSheet>"#.into()),
            ("xl/worksheets/sheet1.xml", format!(r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>{sheet}</sheetData></worksheet>"#)),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(xml.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let data = load(&path, 0).unwrap();
        let _ = std::fs::remove_file(&path);
        // Labels print what the sheet shows.
        assert_eq!(data.headers, ["Name", "Qty"]);
        assert_eq!(data.rows.iter().map(|r| r[1].as_str()).collect::<Vec<_>>(), ["3", "3", "0"]);
        let mut p = crate::model::Project { copies_column: Some("Qty".into()), data: Some(std::sync::Arc::new(data)), ..Default::default() };
        assert_eq!((p.copies_of(0), p.copies_of(1), p.copies_of(2)), (Ok(3), Err("2.5"), Err("0.4")));
        assert!(crate::print_plan::problem(&p, &[0, 1, 2]).unwrap().contains("Record 2 has “2.5” under Qty (the sheet shows “3”)."));
        // The same after saving the label, and for ticked records.
        let saved: crate::model::Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(saved.copies_of(1), Err("2.5"));
        let mut ticked = (**p.data.as_ref().unwrap()).clone();
        (ticked.rows, ticked.source_rows) = (vec![ticked.rows[2].clone()], vec![2]);
        assert_eq!(crate::model::Project { data: Some(std::sync::Arc::new(ticked)), ..p.clone() }.copies_of(0), Err("0.4"));
        // The same in a Weida file, also after an empty row that such a file leaves out.
        let mut gap = (**p.data.as_ref().unwrap()).clone();
        gap.rows.insert(1, vec![String::new(); 2]);
        gap.source_rows = vec![0, 9, 1, 2];
        let weida = crate::formats::wdfx::to_xml(&crate::model::Project { data: Some(std::sync::Arc::new(gap)), ..p.clone() }, "Stock").unwrap();
        let weida = crate::formats::wdfx::parse(&weida).unwrap().project;
        assert_eq!((weida.copies_of(0), weida.copies_of(1), weida.copies_of(2)), (Ok(3), Err("2.5"), Err("0.4")));
        // Typed by hand it is what it says.
        std::sync::Arc::make_mut(p.data.as_mut().unwrap()).set_cell(1, 1, "3".into());
        assert_eq!(p.copies_of(1), Ok(3));
    }

    #[test]
    fn a_column_named_like_a_placeholder_keeps_its_own_values() {
        let d = parse_csv_bytes("t.csv".into(), b"date,SKU,#,ask:Batch,Date 2,time\n31/03/2027,A1,7,B9,x,10:30\n").unwrap();
        assert_eq!(d.headers, ["Date", "SKU", "No.", "Ask Batch", "Date 2", "Time"]);
        assert_eq!(d.resolve("{{Date}} {{No.}} {{Ask Batch}} {{Time}}", 0).unwrap(), "31/03/2027 7 B9 10:30");
        let both = parse_csv_bytes("t.csv".into(), b"Date,date\n1,2\n").unwrap();
        assert_eq!((both.headers.as_slice(), both.resolve("{{Date}}{{Date 2}}", 0).unwrap().as_str()), (["Date".to_string(), "Date 2".into()].as_slice(), "12"));
    }

    #[test]
    fn merge_fields_and_serial() {
        let d = table(
            "test".into(),
            "csv".into(), 0,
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
            "x".into(), 0,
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

#[cfg(test)]
mod import_tests {
    use super::*;

    fn csv(bytes: &[u8]) -> Result<DataSource, String> {
        parse_csv_bytes("t.csv".into(), bytes)
    }

    #[test]
    fn csv_from_any_spreadsheet_program_loads() {
        let expect = |bytes: &[u8], headers: &[&str], rows: &[&[&str]]| {
            let t = csv(bytes).unwrap();
            assert_eq!(t.headers, headers);
            assert_eq!(t.rows, rows);
        };
        expect(b"Name;Price\r\nTea;4,50\r\nJam;5,20\r\n", &["Name", "Price"], &[&["Tea", "4,50"], &["Jam", "5,20"]]);
        expect(b"Name;Price;Note\r\nTea;4;a\r\n", &["Name", "Price", "Note"], &[&["Tea", "4", "a"]]);
        expect(b"Name\tPrice\r\nTea, green\t4\r\n", &["Name", "Price"], &[&["Tea, green", "4"]]);
        expect(b"sep=|\r\nName|Price\r\nTea|4\r\n", &["Name", "Price"], &[&["Tea", "4"]]);
        expect(b"Name,Price\r\n\"Tea; green\",4\r\n", &["Name", "Price"], &[&["Tea; green", "4"]]);
        expect(b"Name\r\nTea, green\r\n", &["Name"], &[&["Tea, green"]]);
        // One name per line, no separator at all.
        expect(b"Name\r\nTea\r\nJam\r\n", &["Name"], &[&["Tea"], &["Jam"]]);
        // UTF-16 ("Unicode text") and UTF-8 with a mark.
        let wide: Vec<u8> = [0xFF, 0xFE].into_iter().chain("Name\tPrice\r\nCrème\t4\r\n".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        expect(&wide, &["Name", "Price"], &[&["Crème", "4"]]);
        expect("\u{feff}Name,Price\nCrème,4\n".as_bytes(), &["Name", "Price"], &[&["Crème", "4"]]);
        // Short rows, separators at the line end, blank rows.
        expect(b"Name,Price\r\nTea,4,\r\nJam\r\n,\r\n", &["Name", "Price"], &[&["Tea", "4"], &["Jam", ""]]);
        expect(b"Name,Price,\r\nTea,4,\r\n", &["Name", "Price"], &[&["Tea", "4"]]);
    }

    #[test]
    fn older_encodings_keep_their_letters() {
        assert_eq!(encoding_rs::WINDOWS_1252.decode_without_bom_handling(b"Caf\xe9").0, "Café");
        // Any device reads it without an error; the letters follow its own code page.
        let t = csv(b"Name,Price\r\nCaf\xe9 au lait,4.50\r\n").unwrap();
        assert!(t.rows[0][0].starts_with("Caf") && t.rows[0][0].ends_with(" au lait"));
    }

    #[test]
    fn a_line_with_too_many_values_is_named() {
        for file in [&b"Name,Price\r\nTea,4\r\nJam,5,6\r\n"[..], b"Name,Price\nTea,4\nJam,5,6\n"] {
            let e = csv(file).unwrap_err();
            assert!(e.contains("Line 3"), "{e}");
        }
    }

    #[test]
    fn columns_without_a_name() {
        let t = csv(b"Name,,Price\r\nTea,,4\r\n").unwrap();
        assert_eq!((t.headers, t.rows), (vec!["Name".to_string(), "Price".into()], vec![vec!["Tea".to_string(), "4".into()]]));
        assert_eq!(csv(b"Name,,Price\r\nTea,x,4\r\n").unwrap().headers, ["Name", "Column B", "Price"]);
        assert_eq!([column_letters(0), column_letters(25), column_letters(26), column_letters(701)], ["A", "Z", "AA", "ZZ"]);
    }

    #[test]
    fn a_workbook_reads_as_the_sheet_shows_it() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/formats.xlsx");
        assert_eq!(sheets(&path).unwrap(), ["Items", "Second"]);
        let t = load(&path, 0).unwrap();
        assert_eq!(t.headers, ["SKU", "Expiry", "Price", "EAN", "Zip", "Packed", "Share", "Paid", "Column I"]);
        assert_eq!(t.rows, [
            ["A1", "31/03/2027", "12.50", "8901234567890", "00123", "2026-12-22 14:05", "25%", "TRUE", "note"],
            ["A2", "30/04/2027", "99.00", "8901234567891", "00007", "2026-12-22 09:30", "7%", "FALSE", ""],
        ]);
        assert_eq!(load(&path, 1).unwrap().headers, ["SKU"]);
    }

    #[test]
    fn far_dates_are_refused_not_a_crash() {
        // Another script's unit, and an offset still being typed.
        for typed in ["{{date+1日}}", "{{date+日}}", "{{date+}}", "{{date-é}}"] {
            assert!(resolve_template(typed, None, 0).is_err(), "{typed}");
        }
        assert!(counter("d,1,1e308", 2).unwrap_err().contains("too large"));
        assert!(counter("n,1,1,4000000000", 0).unwrap_err().contains("wide"));
        assert!(counter("n,1,170141183460469231731687303715884105727", 9).is_err());
        for spec in ["{{date+100000000d}}", "{{date-4000000000w}}", "{{date+4000000000y}}", "{{date+9000y}}"] {
            assert!(resolve_template(spec, None, 0).unwrap_err().contains("too far"), "{spec}");
        }
    }
}
