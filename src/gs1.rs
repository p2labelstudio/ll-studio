//! GS1 element strings for GS1-128 and GS1 DataMatrix: "(01)09501101530003(17)261231(10)ABC".
//! People type the human-readable form; this checks it (known lengths, the GTIN and SSCC check
//! digit, dates) and turns it into what the barcode encodes: FNC1 at the start, and a separator
//! after every variable-length element that is not last.

/// A known Application Identifier: its fixed data length, or the longest variable one.
struct Ai {
    code: &'static str,
    fixed: Option<usize>,
    max: usize,
    /// Numeric only.
    digits: bool,
    /// Ends in a GS1 check digit (GTIN, SSCC, GLN).
    check: bool,
    /// YYMMDD.
    date: bool,
    name: &'static str,
}

const fn fixed(code: &'static str, n: usize, check: bool, date: bool, name: &'static str) -> Ai {
    Ai { code, fixed: Some(n), max: n, digits: true, check, date, name }
}
const fn var(code: &'static str, max: usize, digits: bool, name: &'static str) -> Ai {
    Ai { code, fixed: None, max, digits, check: false, date: false, name }
}

/// The AIs labels use most; others are accepted by their GS1 length class below.
const AIS: &[Ai] = &[
    fixed("00", 18, true, false, "SSCC (serial shipping container)"),
    fixed("01", 14, true, false, "GTIN"),
    fixed("02", 14, true, false, "GTIN of contained items"),
    var("10", 20, false, "Batch or lot"),
    fixed("11", 6, false, true, "Production date"),
    fixed("12", 6, false, true, "Due date"),
    fixed("13", 6, false, true, "Packaging date"),
    fixed("15", 6, false, true, "Best before"),
    fixed("16", 6, false, true, "Sell by"),
    fixed("17", 6, false, true, "Expiry date"),
    fixed("20", 2, false, false, "Variant"),
    var("21", 20, false, "Serial number"),
    var("22", 20, false, "Consumer product variant"),
    var("240", 30, false, "Additional product id"),
    var("241", 30, false, "Customer part number"),
    var("30", 8, true, "Count of items"),
    var("37", 8, true, "Count of trade items"),
    var("400", 30, false, "Customer purchase order"),
    var("401", 30, false, "Consignment number"),
    fixed("410", 13, true, false, "Ship to (GLN)"),
    fixed("414", 13, true, false, "Location (GLN)"),
    var("420", 20, false, "Ship to postal code"),
    var("422", 3, true, "Country of origin"),
    var("7003", 10, true, "Expiration date and time"),
];

/// Weight and measure AIs 310n–369n: six digits, n decimals.
fn measure(code: &str) -> bool {
    code.len() == 4 && code.starts_with('3') && code[1..].bytes().all(|b| b.is_ascii_digit()) && ("310".."370").contains(&&code[..3])
}

/// The GS1 check digit (mod 10, weights 3 and 1 from the right) of `digits` without it.
pub fn check_digit(digits: &str) -> Option<u8> {
    let mut sum = 0u32;
    for (i, b) in digits.bytes().rev().enumerate() {
        if !b.is_ascii_digit() {
            return None;
        }
        sum += (b - b'0') as u32 * if i % 2 == 0 { 3 } else { 1 };
    }
    Some(((10 - sum % 10) % 10) as u8)
}

/// One element: its AI and data.
#[derive(Debug, PartialEq)]
pub struct Element {
    pub ai: String,
    pub data: String,
}

/// Reads "(01)…(10)…". Errors say what is wrong in plain words.
pub fn parse(text: &str) -> Result<Vec<Element>, String> {
    let text = text.trim();
    if !text.starts_with('(') {
        return Err("GS1 content starts with an AI in brackets, for example (01)09501101530003".into());
    }
    let mut out = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let close = rest.find(')').ok_or("An AI bracket is not closed")?;
        let ai = rest[1..close].trim().to_string();
        rest = &rest[close + 1..];
        let end = rest.find('(').unwrap_or(rest.len());
        let data = rest[..end].trim().to_string();
        rest = &rest[end..];
        validate(&ai, &data)?;
        out.push(Element { ai, data });
    }
    if out.is_empty() {
        return Err("Add at least one element, for example (01)09501101530003".into());
    }
    Ok(out)
}

fn validate(ai: &str, data: &str) -> Result<(), String> {
    if ai.len() < 2 || ai.len() > 4 || !ai.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("({ai}) is not an Application Identifier: 2 to 4 digits"));
    }
    if data.is_empty() {
        return Err(format!("({ai}) has no value"));
    }
    if data.contains(|c: char| !(' '..='~').contains(&c)) {
        return Err(format!("({ai}) holds characters GS1 does not allow"));
    }
    let (fixed, max, digits, check, date, name) = match AIS.iter().find(|a| a.code == ai) {
        Some(a) => (a.fixed, a.max, a.digits, a.check, a.date, a.name),
        None if measure(ai) => (Some(6), 6, true, false, false, "measure"),
        None => (None, 90, false, false, false, "element"),
    };
    if digits && !data.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("({ai}) {name} takes digits only"));
    }
    if let Some(n) = fixed {
        if data.len() != n {
            return Err(format!("({ai}) {name} needs exactly {n} digits, not {}", data.len()));
        }
    } else if data.len() > max {
        return Err(format!("({ai}) {name} takes at most {max} characters"));
    }
    if check {
        let (body, last) = data.split_at(data.len() - 1);
        let want = check_digit(body).unwrap_or(0);
        if last.as_bytes()[0] - b'0' != want {
            return Err(format!("({ai}) {name}: the check digit should be {want}"));
        }
    }
    if date {
        let mm: u32 = data[2..4].parse().unwrap_or(0);
        let dd: u32 = data[4..6].parse().unwrap_or(0);
        if !(1..=12).contains(&mm) || dd > 31 {
            return Err(format!("({ai}) {name} is a date as YYMMDD, for example 261231"));
        }
    }
    Ok(())
}

/// Fixed-length AIs never need a separator after them; all others do unless last.
fn needs_separator(ai: &str) -> bool {
    !(AIS.iter().any(|a| a.code == ai && a.fixed.is_some()) || measure(ai))
}

/// The encoded data with `sep` between elements where GS1 requires it (no leading FNC1:
/// the encoder adds it).
pub fn encoded(elements: &[Element], sep: char) -> String {
    let mut out = String::new();
    for (i, e) in elements.iter().enumerate() {
        out.push_str(&e.ai);
        out.push_str(&e.data);
        if i + 1 < elements.len() && needs_separator(&e.ai) {
            out.push(sep);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_checks_and_encodes() {
        let e = parse("(01)09501101530003(17)261231(10)ABC123(21)42").unwrap();
        assert_eq!(e.len(), 4);
        assert_eq!(encoded(&e, '|'), "010950110153000317261231" .to_string() + "10ABC123|2142");
    }

    #[test]
    fn explains_mistakes() {
        assert!(parse("(01)09501101530004").unwrap_err().contains("check digit should be 3"));
        assert!(parse("(01)123").unwrap_err().contains("exactly 14"));
        assert!(parse("(17)261331").unwrap_err().contains("YYMMDD"));
        assert!(parse("01095").unwrap_err().contains("brackets"));
        assert!(parse("(3103)000123(10)A").is_ok());
    }

    #[test]
    fn check_digit_of_known_numbers() {
        assert_eq!(check_digit("0950110153000"), Some(3));
        assert_eq!(check_digit("00614141123456789"), Some(0));
    }
}
