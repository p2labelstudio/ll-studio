//! Lengths as the person reads and types them. Labels always keep millimetres; inches are a
//! way of showing them. Typing "4 in", "10 cm" or "100 mm" works whichever unit is shown.
use std::sync::atomic::{AtomicBool, Ordering};

const MM_PER_INCH: f32 = 25.4;

/// Whether lengths are shown in inches.
#[cfg(not(test))]
static INCHES: AtomicBool = AtomicBool::new(false);
// Tests run side by side: each has its own.
#[cfg(test)]
thread_local!(static INCHES: AtomicBool = const { AtomicBool::new(false) });

#[cfg(not(test))]
fn with_inches<T>(f: impl FnOnce(&AtomicBool) -> T) -> T {
    f(&INCHES)
}
#[cfg(test)]
fn with_inches<T>(f: impl FnOnce(&AtomicBool) -> T) -> T {
    INCHES.with(f)
}

pub fn inches() -> bool {
    with_inches(|i| i.load(Ordering::Relaxed))
}

pub fn use_inches(on: bool) {
    with_inches(|i| i.store(on, Ordering::Relaxed));
}

pub fn suffix() -> &'static str {
    if inches() { " in" } else { " mm" }
}

/// Without zeros at the end: "3", "0.5", "-1.25".
fn short(v: f32, decimals: usize) -> String {
    let s = format!("{v:.decimals$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { &s };
    if s == "-0" { "0".into() } else { s.into() }
}

/// The number alone, in the unit shown.
pub fn number(mm: f32) -> String {
    if inches() { short(mm / MM_PER_INCH, 3) } else { short(mm, 2) }
}

/// "3 mm", "0.125 in".
pub fn length(mm: f32) -> String {
    number(mm) + suffix()
}

/// A length in a sentence, where thousandths only distract: "6.3 mm", "0.25 in".
pub fn about(mm: f32) -> String {
    format!("{}{}", if inches() { short(mm / MM_PER_INCH, 2) } else { short(mm, 1) }, suffix())
}

/// "60 × 40 mm", "4 × 6 in".
pub fn size(width: f32, height: f32) -> String {
    let n = |mm: f32| if inches() { short(mm / MM_PER_INCH, 2) } else { short(mm, 1) };
    format!("{} × {}{}", n(width), n(height), suffix())
}

/// A size of label stock by the name it is sold under: rolls made in inches are "4 × 6 in"
/// also where lengths are shown in millimetres.
pub fn stock(width: f32, height: f32) -> String {
    let quarters = |mm: f32| (mm / MM_PER_INCH * 4.).fract().abs() < 0.001 || (mm / MM_PER_INCH * 4.).fract().abs() > 0.999;
    if !inches() && quarters(width) && quarters(height) {
        format!("{} × {} in", short(width / MM_PER_INCH, 2), short(height / MM_PER_INCH, 2))
    } else {
        size(width, height)
    }
}

/// What somebody typed, in millimetres. A number without a unit is in the unit shown; a comma
/// is a decimal point.
pub fn parse(text: &str) -> Option<f32> {
    let text = text.trim().to_lowercase().replace(',', ".");
    let end = text.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | ' '))).unwrap_or(text.len());
    let value: f32 = text[..end].replace(' ', "").parse().ok()?;
    let mm = match text[end..].trim() {
        "" if inches() => value * MM_PER_INCH,
        "" | "mm" => value,
        "cm" => value * 10.,
        "in" | "inch" | "inches" | "\"" | "”" | "″" => value * MM_PER_INCH,
        _ => return None,
    };
    mm.is_finite().then_some(mm)
}

/// One value of the person's own region settings in Windows.
#[cfg(all(windows, not(test)))]
fn windows_region(kind: u32) -> Option<String> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocaleInfoEx(name: *const u16, kind: u32, data: *mut u16, len: i32) -> i32;
    }
    let mut out = [0u16; 32];
    // SAFETY: a null name means the person's own locale; the buffer's length is given.
    let n = unsafe { GetLocaleInfoEx(std::ptr::null(), kind, out.as_mut_ptr(), out.len() as i32) };
    (n > 1).then(|| String::from_utf16_lossy(&out[..n as usize - 1]))
}

/// Uses the units and the currency this computer is set to (the phone apps send theirs).
#[cfg(all(windows, not(test)))]
pub fn follow_system() {
    const LOCALE_IMEASURE: u32 = 0x0d;
    const LOCALE_SCURRENCY: u32 = 0x14;
    const LOCALE_SISO3166CTRYNAME: u32 = 0x5a;
    use_inches(windows_region(LOCALE_IMEASURE).as_deref() == Some("1"));
    set_market(&windows_region(LOCALE_SISO3166CTRYNAME).unwrap_or_default(), &windows_region(LOCALE_SCURRENCY).unwrap_or_default());
}

/// Tests see millimetres on every computer; the ones about inches switch to them.
#[cfg(test)]
pub fn follow_system() {}

#[cfg(all(not(windows), not(test)))]
pub fn follow_system() {
    let set = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let region = |k: &str| set("LC_ALL").or_else(|| set(k)).or_else(|| set("LANG")).and_then(|l| l.split(['.', '@']).next().and_then(|l| l.split_once('_')).map(|(_, country)| country.to_string())).unwrap_or_default();
    use_inches(matches!(region("LC_MEASUREMENT").as_str(), "US" | "LR" | "MM"));
    let country = region("LC_MONETARY");
    let currency = match country.as_str() {
        "IN" => "₹",
        "GB" => "£",
        "JP" | "CN" => "¥",
        "AT" | "BE" | "CY" | "DE" | "EE" | "ES" | "FI" | "FR" | "GR" | "HR" | "IE" | "IT" | "LT" | "LU" | "LV" | "MT" | "NL" | "PT" | "SI" | "SK" => "€",
        _ => "$",
    };
    set_market(&country, currency);
}

/// Where the ready-made labels are used: the country and its currency sign.
static MARKET: std::sync::RwLock<Option<(String, String)>> = std::sync::RwLock::new(None);

pub fn set_market(country: &str, currency: &str) {
    if let Ok(mut market) = MARKET.write() {
        *market = Some((country.to_uppercase(), if currency.trim().is_empty() { "$".into() } else { currency.trim().into() }));
    }
}

/// The country the ready-made labels are drawn for, to keep their pictures apart.
pub fn country() -> String {
    MARKET.read().ok().and_then(|m| m.as_ref().map(|(country, _)| country.clone())).unwrap_or_default()
}

/// The shops whose shipping PDFs are named here first: India's in India, else the one sold in most countries.
pub fn shops() -> &'static str {
    if other_currency().is_none() { "Amazon, Flipkart, Meesho or another shop" } else { "Amazon or another shop" }
}

/// The currency sign for prices on ready-made labels; None in India, whose prices, "MRP" and
/// declarations the designs are drawn with (and before a region is known).
pub fn other_currency() -> Option<String> {
    MARKET.read().ok()?.as_ref().filter(|(country, _)| country != "IN" && !country.is_empty()).map(|(_, currency)| currency.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One test: the unit shown is the same for the whole app.
    #[test]
    fn lengths_are_read_and_shown_in_either_unit() {
        assert_eq!((length(3.), length(0.5), length(-1.25), length(-0.001)), ("3 mm".into(), "0.5 mm".into(), "-1.25 mm".into(), "0 mm".into()));
        assert_eq!(size(101.6, 152.4), "101.6 × 152.4 mm");
        assert_eq!(length(100.), "100 mm");
        assert_eq!((stock(101.6, 152.4), stock(50.8, 25.4), stock(100., 150.)), ("4 × 6 in".into(), "2 × 1 in".into(), "100 × 150 mm".into()));
        for (typed, mm) in [("4 in", 101.6), ("4\"", 101.6), ("10 cm", 100.), ("7,5", 7.5), ("-2", -2.), ("60 mm", 60.)] {
            assert!((parse(typed).unwrap() - mm).abs() < 0.001, "{typed}");
        }
        assert!(parse("abc").is_none() && parse("4 feet").is_none() && parse("").is_none());
        use_inches(true);
        assert_eq!(about(6.35), "0.25 in");
        assert_eq!((size(101.6, 152.4), length(3.175)), ("4 × 6 in".into(), "0.125 in".into()));
        assert!((parse("2").unwrap() - 50.8).abs() < 0.001 && (parse("60 mm").unwrap() - 60.).abs() < 0.001);
        use_inches(false);
    }
}
