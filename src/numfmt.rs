//! Spreadsheet number formats: turns a cell's stored number into the text the spreadsheet
//! shows (`46477` with `dd/mm/yyyy` is `31/03/2027`, `12.5` with `0.00` is `12.50`), so a
//! label prints what the person sees in their sheet.
use std::sync::RwLock;

/// The short date of this computer or phone, as a number format. Spreadsheets save their
/// ordinary date format as "the system's short date", not as a pattern.
static SHORT_DATE: RwLock<String> = RwLock::new(String::new());

/// Sets the short date pattern (`dd/MM/yyyy`, `M/d/yyyy`…). Anything that is not a full
/// date is ignored.
pub fn set_short_date(pattern: &str) {
    let lower = pattern.trim().to_ascii_lowercase();
    if ["d", "m", "y"].iter().all(|p| lower.contains(p)) {
        *SHORT_DATE.write().unwrap_or_else(|e| e.into_inner()) = lower;
    }
}

pub fn short_date() -> String {
    let set = SHORT_DATE.read().unwrap_or_else(|e| e.into_inner()).clone();
    if set.is_empty() { "dd/mm/yyyy".into() } else { set }
}

/// Takes the short date from the computer's settings (the phone apps pass theirs in).
pub fn use_system_short_date() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetLocaleInfoEx(locale: *const u16, kind: u32, out: *mut u16, len: i32) -> i32;
        }
        const SHORT_DATE_PATTERN: u32 = 0x1F;
        let mut buffer = [0u16; 80];
        // A null locale name is the user's own settings.
        let n = unsafe { GetLocaleInfoEx(std::ptr::null(), SHORT_DATE_PATTERN, buffer.as_mut_ptr(), buffer.len() as i32) };
        if n > 1 {
            set_short_date(&String::from_utf16_lossy(&buffer[..n as usize - 1]));
        }
    }
    #[cfg(not(windows))]
    {
        let locale = ["LC_ALL", "LC_TIME", "LANG"].iter().filter_map(|v| std::env::var(v).ok()).find(|v| !v.is_empty()).unwrap_or_default();
        if locale.starts_with("en_US") {
            set_short_date("m/d/yyyy");
        }
    }
}

/// The formats every spreadsheet knows by number (ECMA-376, 18.8.30). `None` is General.
pub fn builtin(id: u32) -> Option<String> {
    Some(
        match id {
            1 => "0",
            2 => "0.00",
            3 => "#,##0",
            4 => "#,##0.00",
            9 => "0%",
            10 => "0.00%",
            11 => "0.00E+00",
            14 => return Some(short_date()),
            15 => "d-mmm-yy",
            16 => "d-mmm",
            17 => "mmm-yy",
            18 => "h:mm AM/PM",
            19 => "h:mm:ss AM/PM",
            20 => "h:mm",
            21 => "h:mm:ss",
            22 => return Some(format!("{} h:mm", short_date())),
            37 | 38 => "#,##0;-#,##0",
            39 | 40 => "#,##0.00;-#,##0.00",
            45 => "mm:ss",
            46 => "[h]:mm:ss",
            47 => "mm:ss.0",
            48 => "##0.0E+0",
            49 => "@",
            _ => return None,
        }
        .to_string(),
    )
}

/// A number as General shows it: no float noise (0.1 + 0.2 is 0.3), no exponent for codes.
pub fn general(v: f64) -> String {
    if !v.is_finite() {
        return String::new();
    }
    if v == v.trunc() && v.abs() < 1e15 {
        return format!("{v:.0}");
    }
    // Spreadsheets keep 15 significant digits.
    let magnitude = v.abs().log10().floor() as i32;
    let places = (14 - magnitude).clamp(0, 30) as usize;
    let text = format!("{v:.places$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        text
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Part {
    /// `0`, `#` or `?`.
    Digit(char),
    Point,
    Comma,
    Percent,
    /// `E+` or `E-`: whether a plus sign shows.
    Exponent(bool),
    Text(String),
    /// A run of one date letter: y, m, d, h or s.
    Date(char, usize),
    /// `[h]`, `[m]`, `[s]`: the whole duration in that unit.
    Elapsed(char, usize),
    /// Fractions of a second after `ss`.
    Fraction(usize),
    /// AM/PM (`true`) or A/P.
    HalfDay(bool),
    /// `@`: the cell's own text.
    Cell,
}

#[derive(Default, Debug)]
struct Section {
    parts: Vec<Part>,
    condition: Option<(String, f64)>,
    /// Has an `@`: made for text.
    text: bool,
}

/// Splits at `;` outside quotes, escapes and brackets.
fn sections(format: &str) -> Vec<Section> {
    let mut out = vec![String::new()];
    let (mut quoted, mut bracket) = (false, false);
    let mut chars = format.chars();
    while let Some(c) = chars.next() {
        let last = out.last_mut().expect("never empty");
        match c {
            '\\' if !quoted => {
                last.push(c);
                last.extend(chars.next());
            }
            '"' => {
                quoted = !quoted;
                last.push(c);
            }
            '[' if !quoted => {
                bracket = true;
                last.push(c);
            }
            ']' if !quoted => {
                bracket = false;
                last.push(c);
            }
            ';' if !quoted && !bracket => out.push(String::new()),
            _ => last.push(c),
        }
    }
    out.iter().map(|s| section(s)).collect()
}

fn section(text: &str) -> Section {
    let mut s = Section::default();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let literal = |parts: &mut Vec<Part>, t: &str| match parts.last_mut() {
        Some(Part::Text(last)) => last.push_str(t),
        _ => parts.push(Part::Text(t.to_string())),
    };
    while i < chars.len() {
        let c = chars[i];
        let rest: String = chars[i..].iter().take(5).collect::<String>().to_ascii_uppercase();
        match c {
            '"' => {
                let end = chars[i + 1..].iter().position(|c| *c == '"').map_or(chars.len(), |n| i + 1 + n);
                literal(&mut s.parts, &chars[i + 1..end].iter().collect::<String>());
                i = end + 1;
                continue;
            }
            '\\' => {
                if let Some(next) = chars.get(i + 1) {
                    literal(&mut s.parts, &next.to_string());
                }
                i += 2;
                continue;
            }
            // A space as wide as the next character, and a character repeated to fill the cell.
            '_' => {
                literal(&mut s.parts, " ");
                i += 2;
                continue;
            }
            '*' => {
                i += 2;
                continue;
            }
            '[' => {
                let end = chars[i..].iter().position(|c| *c == ']').map_or(chars.len(), |n| i + n);
                let inner: String = chars[i + 1..end.min(chars.len())].iter().collect();
                let lower = inner.to_ascii_lowercase();
                let first = lower.chars().next().unwrap_or(' ');
                if matches!(first, 'h' | 'm' | 's') && lower.chars().all(|c| c == first) {
                    s.parts.push(Part::Elapsed(first, lower.len()));
                } else if let Some(currency) = inner.strip_prefix('$') {
                    // [$₹-4009]: the symbol, then a language code.
                    let symbol = currency.split_once('-').map_or(currency, |(symbol, _)| symbol);
                    literal(&mut s.parts, symbol);
                } else if matches!(first, '<' | '>' | '=') {
                    let split = inner.find(|c: char| !matches!(c, '<' | '>' | '=')).unwrap_or(inner.len());
                    if let Ok(limit) = inner[split..].trim().parse() {
                        s.condition = Some((inner[..split].to_string(), limit));
                    }
                }
                // Colours and language codes change nothing on a label.
                i = end + 1;
                continue;
            }
            '0' | '#' | '?' => s.parts.push(Part::Digit(c)),
            '.' => {
                let zeros = chars[i + 1..].iter().take_while(|c| **c == '0').count();
                let after_seconds = matches!(s.parts.last(), Some(Part::Date('s', _) | Part::Elapsed('s', _)));
                if zeros > 0 && after_seconds {
                    s.parts.push(Part::Fraction(zeros));
                    i += 1 + zeros;
                    continue;
                }
                s.parts.push(Part::Point);
            }
            ',' => s.parts.push(Part::Comma),
            '%' => s.parts.push(Part::Percent),
            '@' => {
                s.parts.push(Part::Cell);
                s.text = true;
            }
            _ if rest.starts_with("E+") || rest.starts_with("E-") => {
                s.parts.push(Part::Exponent(chars[i + 1] == '+'));
                i += 2;
                continue;
            }
            _ if rest.starts_with("AM/PM") => {
                s.parts.push(Part::HalfDay(true));
                i += 5;
                continue;
            }
            _ if rest.starts_with("A/P") => {
                s.parts.push(Part::HalfDay(false));
                i += 3;
                continue;
            }
            'y' | 'Y' | 'm' | 'M' | 'd' | 'D' | 'h' | 'H' | 's' | 'S' => {
                let letter = c.to_ascii_lowercase();
                let n = chars[i..].iter().take_while(|c| c.to_ascii_lowercase() == letter).count();
                s.parts.push(Part::Date(letter, n));
                i += n;
                continue;
            }
            _ if rest.starts_with("GENER") && chars.len() >= i + 7 => {
                // "General" inside a longer format, such as General" kg".
                s.parts.push(Part::Cell);
                i += 7;
                continue;
            }
            _ => literal(&mut s.parts, &c.to_string()),
        }
        i += 1;
    }
    s
}

fn is_date(s: &Section) -> bool {
    s.parts.iter().any(|p| matches!(p, Part::Date(..) | Part::Elapsed(..) | Part::HalfDay(_)))
}

/// Whether a format shows dates or times.
pub fn shows_date(format: &str) -> bool {
    sections(format).first().is_some_and(is_date)
}

/// `value` as the spreadsheet shows it with `format`. `epoch_1904`: the workbook counts its
/// days from 1904.
/// A text cell as the sheet shows it: `"LOT-"@` puts LOT- in front. Text has its own part of
/// a format, the fourth or one with an `@`; other formats leave it alone.
pub fn text(value: &str, format: &str) -> String {
    let all = sections(format);
    let Some(part) = all.get(3).or_else(|| all.last().filter(|s| s.text)) else { return value.to_string() };
    part.parts
        .iter()
        .map(|p| match p {
            Part::Text(t) => t.as_str(),
            Part::Cell => value,
            _ => "",
        })
        .collect()
}

pub fn apply(value: f64, format: &str, epoch_1904: bool) -> String {
    let format = format.trim();
    if format.is_empty() || format.eq_ignore_ascii_case("general") {
        return general(value);
    }
    let all = sections(format);
    let conditional = all.iter().any(|s| s.condition.is_some());
    let numeric = if all.len() > 3 { &all[..3] } else { &all[..] };
    // The section to use, and whether it writes its own minus sign.
    let (chosen, own_sign) = if conditional {
        let hit = numeric.iter().find(|s| match &s.condition {
            Some((op, limit)) => match op.as_str() {
                "<" => value < *limit,
                "<=" => value <= *limit,
                ">" => value > *limit,
                ">=" => value >= *limit,
                "=" => value == *limit,
                "<>" => value != *limit,
                _ => false,
            },
            None => true,
        });
        (hit.or(numeric.last()), false)
    } else {
        match numeric.len() {
            0 => (None, false),
            1 => (numeric.first(), false),
            2 => if value < 0. { (numeric.get(1), true) } else { (numeric.first(), false) },
            _ => match value {
                v if v < 0. => (numeric.get(1), true),
                0. => (numeric.get(2), false),
                _ => (numeric.first(), false),
            },
        }
    };
    let Some(chosen) = chosen else { return general(value) };
    if is_date(chosen) {
        // A negative or impossible date shows as #### in the sheet; the number says more.
        return date(value, chosen, epoch_1904).unwrap_or_else(|| general(value));
    }
    number(if own_sign { value.abs() } else { value }, chosen)
}

fn number(value: f64, s: &Section) -> String {
    let slots = s.parts.iter().filter(|p| matches!(p, Part::Digit(_))).count();
    if slots == 0 {
        // Only text, or the value as it is.
        return s
            .parts
            .iter()
            .map(|p| match p {
                Part::Text(t) => t.clone(),
                Part::Cell => general(value),
                Part::Percent => "%".into(),
                Part::Point => ".".into(),
                Part::Comma => ",".into(),
                _ => String::new(),
            })
            .collect();
    }
    let last_slot = s.parts.iter().rposition(|p| matches!(p, Part::Digit(_))).unwrap_or(0);
    let exponent = s.parts.iter().position(|p| matches!(p, Part::Exponent(_)));
    let mantissa_end = exponent.unwrap_or(s.parts.len());
    let point = s.parts[..mantissa_end].iter().position(|p| *p == Part::Point);
    let mut scaled = value;
    for p in &s.parts {
        if *p == Part::Percent {
            scaled *= 100.;
        }
    }
    // Commas right after the last digit each divide by a thousand.
    let trailing = s.parts[last_slot + 1..].iter().take_while(|p| **p == Part::Comma).count();
    scaled /= 1000f64.powi(trailing as i32);
    let whole_end = point.unwrap_or(mantissa_end);
    let first_slot = s.parts.iter().position(|p| matches!(p, Part::Digit(_))).unwrap_or(0);
    let last_whole = s.parts[..whole_end].iter().rposition(|p| matches!(p, Part::Digit(_)));
    let grouped = last_whole.is_some_and(|end| s.parts[first_slot..end].contains(&Part::Comma));
    let decimals: Vec<char> = point.map_or_else(Vec::new, |p| {
        s.parts[p..mantissa_end].iter().filter_map(|p| if let Part::Digit(c) = p { Some(*c) } else { None }).collect()
    });
    let mut power = 0i32;
    if exponent.is_some() && scaled != 0. {
        let whole_slots = s.parts[..whole_end].iter().filter(|p| matches!(p, Part::Digit(_))).count().max(1) as i32;
        power = scaled.abs().log10().floor() as i32;
        power = if whole_slots > 1 { power.div_euclid(whole_slots) * whole_slots } else { power };
        scaled /= 10f64.powi(power);
    }
    // Ties round away from zero, as spreadsheets do (1.005 is stored a hair below).
    let places = decimals.len().min(15);
    let factor = 10f64.powi(places as i32);
    let shifted = scaled.abs() * factor;
    let rounded = if shifted < 1e15 { (shifted + 0.5 + (shifted.max(1.) * 1e-13).min(1e-6)).floor() / factor } else { scaled.abs() };
    let text = format!("{rounded:.places$}");
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    let whole = if whole == "0" { "" } else { whole };
    let negative = value < 0. && rounded != 0.;

    // The whole part, written from the right so each slot takes one digit and the first
    // slot takes all that are left.
    let mut digits: Vec<char> = whole.chars().collect();
    let mut right: Vec<String> = Vec::new();
    let mut written = 0usize;
    let mut slots_left = s.parts[..whole_end].iter().filter(|p| matches!(p, Part::Digit(_))).count();
    let push_digit = |right: &mut Vec<String>, written: &mut usize, c: char| {
        if grouped && *written > 0 && written.is_multiple_of(3) {
            right.push(",".into());
        }
        right.push(c.to_string());
        *written += 1;
    };
    for p in s.parts[..whole_end].iter().rev() {
        match p {
            Part::Digit(kind) => {
                slots_left -= 1;
                match digits.pop() {
                    Some(d) => push_digit(&mut right, &mut written, d),
                    None if *kind == '0' => push_digit(&mut right, &mut written, '0'),
                    None if *kind == '?' => right.push(" ".into()),
                    None => {}
                }
                if slots_left == 0 {
                    while let Some(d) = digits.pop() {
                        push_digit(&mut right, &mut written, d);
                    }
                }
            }
            Part::Text(t) => right.push(t.clone()),
            Part::Percent => right.push("%".into()),
            Part::Cell => right.push(general(value)),
            _ => {}
        }
    }
    let mut out: String = right.into_iter().rev().collect();
    if last_whole.is_none() {
        // ".00": no slot for the whole part, but its digits still show.
        out.push_str(whole);
    }
    if let Some(at) = point {
        // Trailing # places drop their zeros.
        let mut keep = decimals.len();
        while keep > 0 && decimals[keep - 1] == '#' && fraction.as_bytes().get(keep - 1).is_none_or(|b| *b == b'0') {
            keep -= 1;
        }
        out.push('.');
        let mut n = 0;
        for p in &s.parts[at + 1..mantissa_end] {
            match p {
                Part::Digit(_) => {
                    if n < keep {
                        out.push(fraction.chars().nth(n).unwrap_or('0'));
                    }
                    n += 1;
                }
                Part::Text(t) => out.push_str(t),
                Part::Percent => out.push('%'),
                _ => {}
            }
        }
    }
    if let Some(at) = exponent {
        let width = s.parts[at..].iter().filter(|p| matches!(p, Part::Digit(_))).count();
        let sign = if power < 0 { "-" } else if s.parts[at] == Part::Exponent(true) { "+" } else { "" };
        out.push_str(&format!("E{sign}{:0width$}", power.abs()));
        for p in &s.parts[at + 1..] {
            if let Part::Text(t) = p {
                out.push_str(t);
            }
        }
    }
    if negative { format!("-{out}") } else { out }
}

const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December",
];

fn date(value: f64, s: &Section, epoch_1904: bool) -> Option<String> {
    use chrono::{Datelike, Timelike};
    if !(0. ..2_958_466.).contains(&value) {
        return None;
    }
    let fraction = s.parts.iter().find_map(|p| if let Part::Fraction(n) = p { Some(*n) } else { None }).unwrap_or(0);
    let has_seconds = s.parts.iter().any(|p| matches!(p, Part::Date('s', _) | Part::Elapsed('s', _)));
    // Whole seconds round (12:59:59.9996 is 13:00); minutes alone do not.
    let millis = (value * 86_400_000.).round() as i64;
    let millis = if has_seconds && fraction == 0 { (millis + 500) / 1000 * 1000 } else { millis };
    let days = millis.div_euclid(86_400_000);
    let base = if epoch_1904 {
        chrono::NaiveDate::from_ymd_opt(1904, 1, 1)?
    } else if days < 60 {
        // Before the leap day of 1900 that spreadsheets believe in.
        chrono::NaiveDate::from_ymd_opt(1899, 12, 31)?
    } else {
        chrono::NaiveDate::from_ymd_opt(1899, 12, 30)?
    };
    let day = base.checked_add_signed(chrono::Duration::days(days))?;
    let time = chrono::NaiveTime::from_num_seconds_from_midnight_opt(
        (millis.rem_euclid(86_400_000) / 1000) as u32,
        ((millis % 1000) * 1_000_000) as u32,
    )?;
    let half = s.parts.iter().any(|p| matches!(p, Part::HalfDay(_)));
    let hour = if half { time.hour12().1 } else { time.hour() };
    let pad = |v: u32, n: usize| if n >= 2 { format!("{v:02}") } else { v.to_string() };
    let mut out = String::new();
    for (i, p) in s.parts.iter().enumerate() {
        match p {
            Part::Date('y', n) => out.push_str(&if *n <= 2 { format!("{:02}", day.year() % 100) } else { day.year().to_string() }),
            Part::Date('d', n) => out.push_str(&match n {
                1 | 2 => pad(day.day(), *n),
                3 => day.format("%a").to_string(),
                _ => day.format("%A").to_string(),
            }),
            Part::Date('m', n) => {
                // Beside hours or seconds, m is minutes.
                let units = |p: &&Part| matches!(p, Part::Date(..) | Part::Elapsed(..));
                let before = s.parts[..i].iter().rev().find(units);
                let after = s.parts[i + 1..].iter().find(units);
                let minutes = *n <= 2
                    && (matches!(before, Some(Part::Date('h', _) | Part::Elapsed('h', _)))
                        || matches!(after, Some(Part::Date('s', _) | Part::Elapsed('s', _))));
                let name = MONTHS[day.month0() as usize];
                out.push_str(&match n {
                    _ if minutes => pad(time.minute(), *n),
                    1 | 2 => pad(day.month(), *n),
                    3 => name[..3].to_string(),
                    5 => name[..1].to_string(),
                    _ => name.to_string(),
                });
            }
            Part::Date('h', n) => out.push_str(&pad(hour, *n)),
            Part::Date(_, n) => out.push_str(&pad(time.second(), *n)),
            Part::Elapsed(unit, n) => {
                let total = millis / match unit {
                    'h' => 3_600_000,
                    'm' => 60_000,
                    _ => 1000,
                };
                out.push_str(&format!("{total:0width$}", width = *n));
            }
            Part::Fraction(n) => {
                let ms = format!("{:03}", millis.rem_euclid(1000));
                out.push_str(&format!(".{:0<width$}", &ms[..(*n).min(3)], width = *n));
            }
            Part::HalfDay(long) => {
                let pm = time.hour() >= 12;
                out.push_str(match (long, pm) {
                    (true, true) => "PM",
                    (true, false) => "AM",
                    (false, true) => "P",
                    (false, false) => "A",
                });
            }
            Part::Text(t) => out.push_str(t),
            Part::Point => out.push('.'),
            Part::Comma => out.push(','),
            Part::Digit(c) => out.push(*c),
            _ => {}
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::{apply, general};

    #[test]
    fn dates_and_times_show_as_in_the_sheet() {
        for (value, format, shown) in [
            (46477., "dd/mm/yyyy", "31/03/2027"),
            (46477., "m/d/yyyy", "3/31/2027"),
            (46477., "yyyy\\-mm\\-dd;@", "2027-03-31"),
            (46477., "[$-409]d\\-mmm\\-yy;@", "31-Mar-27"),
            (46477., "dddd, mmmm dd, yyyy", "Wednesday, March 31, 2027"),
            (46477., "mmm-yy", "Mar-27"),
            (46477., "dd.mm.yy", "31.03.27"),
            (46477.5625, "dd/mm/yyyy hh:mm", "31/03/2027 13:30"),
            (46477.5625, "h:mm AM/PM", "1:30 PM"),
            (0.0423611111, "mm:ss", "01:00"),
            (1.5, "[h]:mm:ss", "36:00:00"),
            (45943.541, "hh:mm:ss.000", "12:59:02.400"),
            (1., "dd/mm/yyyy", "01/01/1900"),
            (61., "dd/mm/yyyy", "01/03/1900"),
        ] {
            assert_eq!(apply(value, format, false), shown, "{value} as {format}");
        }
        assert_eq!(apply(0., "dd/mm/yyyy", true), "01/01/1904");
        assert_eq!(apply(-1., "dd/mm/yyyy", false), "-1");
    }

    #[test]
    fn numbers_keep_their_decimals_zeros_and_signs() {
        for (value, format, shown) in [
            (12.5, "0.00", "12.50"),
            (123., "00000", "00123"),
            (1234567.891, "#,##0.00", "1,234,567.89"),
            (1.005, "0.00", "1.01"),
            (2.5, "0", "3"),
            (0.25, "0%", "25%"),
            (0.1234, "0.0%", "12.3%"),
            (99., "\"MRP \"[$₹-4009]\\ #,##0.00", "MRP ₹ 99.00"),
            (5., "0\" kg\"", "5 kg"),
            (-5., "0.00", "-5.00"),
            (-5., "0.00;(0.00)", "(5.00)"),
            (0., "0.00;-0.00;\"free\"", "free"),
            (0., "#", ""),
            (0.5, "#.##", ".5"),
            (12., "0.##", "12."),
            (1500., "0.0,\"k\"", "1.5k"),
            (9876543210., "(###) ###\\-####", "(987) 654-3210"),
            (12345., "0.00E+00", "1.23E+04"),
            (8901234567890., "0", "8901234567890"),
            (999999999999999., "0", "999999999999999"),
            (99999999.995, "0.00", "100000000.00"),
            (-0.001, "0.00", "0.00"),
            (12500000., "[>=10000000]##\\,##\\,##\\,##0;[>=100000]##\\,##\\,##0;##,##0", "1,25,00,000"),
            (125000., "[>=10000000]##\\,##\\,##\\,##0;[>=100000]##\\,##\\,##0;##,##0", "1,25,000"),
            (7., "General\" pcs\"", "7 pcs"),
            (3., "@", "3"),
        ] {
            assert_eq!(apply(value, format, false), shown, "{value} as {format}");
        }
    }

    #[test]
    fn text_shows_what_its_format_adds() {
        for (format, shown) in [
            ("0;[Red]-0;0;\"LOT-\"@", "LOT-A123"),
            ("\"LOT-\"@", "LOT-A123"),
            ("@", "A123"),
            ("0.00", "A123"),
            ("dd/mm/yyyy", "A123"),
            ("General\" kg\"", "A123"),
            ("0;-0;0;", ""),
        ] {
            assert_eq!(super::text("A123", format), shown, "{format}");
        }
    }

    #[test]
    fn general_has_no_float_noise() {
        for (value, shown) in [
            (0.1 + 0.2, "0.3"),
            (12.5, "12.5"),
            (8901234567890., "8901234567890"),
            (-3., "-3"),
            (1. / 3., "0.333333333333333"),
            (0.00001, "0.00001"),
        ] {
            assert_eq!(general(value), shown);
        }
    }
}
