//! Linear barcodes that rxing cannot draw: Code 11, MSI (Modified Plessey) and Plessey.
//! Each symbol is a run of bars and spaces given as widths in modules (bar first); the result
//! is one flag per module, true for a dark one.

/// Expands bar/space widths (starting with a bar) into modules.
fn modules(widths: &str) -> Vec<bool> {
    let mut out = Vec::new();
    for (i, w) in widths.bytes().enumerate() {
        out.extend(std::iter::repeat(i % 2 == 0).take((w - b'0') as usize));
    }
    out
}

/// Code 11 (USD-8): digits and "-", with check digit C, and K as well from 10 characters on.
pub fn code11(content: &str) -> Result<Vec<bool>, String> {
    // Five elements per character (1 narrow, 2 wide) and a narrow gap after each.
    const TABLE: [&str; 11] = ["111121", "211121", "121121", "221111", "112121", "212111", "122111", "111221", "211211", "211111", "112111"];
    let values: Vec<usize> = content
        .chars()
        .map(|c| match c {
            '0'..='9' => Ok(c as usize - '0' as usize),
            '-' => Ok(10),
            _ => Err("Code 11 takes digits and \"-\" only".to_string()),
        })
        .collect::<Result<_, _>>()?;
    let check = |values: &[usize], cycle: usize| -> usize {
        values.iter().rev().enumerate().map(|(i, v)| (i % cycle + 1) * v).sum::<usize>() % 11
    };
    let mut all = values.clone();
    all.push(check(&values, 10));
    if values.len() >= 10 {
        all.push(check(&all, 9));
    }
    let mut widths = String::from("112211");
    for v in all {
        widths.push_str(TABLE[v]);
    }
    widths.push_str("11221");
    Ok(modules(&widths))
}

/// MSI (Modified Plessey): digits, four bits each (high bit first), with a mod 10 check digit.
pub fn msi(content: &str) -> Result<Vec<bool>, String> {
    if !content.bytes().all(|b| b.is_ascii_digit()) {
        return Err("MSI takes digits only".into());
    }
    let digits: Vec<u32> = content.bytes().map(|b| (b - b'0') as u32).collect();
    // Luhn: from the right, every other digit (the last one first) is doubled.
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(i, d)| if i % 2 == 0 { let x = d * 2; x / 10 + x % 10 } else { *d })
        .sum();
    let check = (10 - sum % 10) % 10;
    let mut widths = String::from("21");
    for d in digits.iter().chain(std::iter::once(&check)) {
        for bit in (0..4).rev() {
            widths.push_str(if d >> bit & 1 == 1 { "21" } else { "12" });
        }
    }
    widths.push_str("121");
    Ok(modules(&widths))
}

/// Plessey: hexadecimal digits, four bits each (low bit first), with an 8-bit CRC.
pub fn plessey(content: &str) -> Result<Vec<bool>, String> {
    let digits: Vec<u8> = content
        .chars()
        .map(|c| c.to_digit(16).map(|d| d as u8).ok_or_else(|| "Plessey takes digits 0-9 and A-F only".to_string()))
        .collect::<Result<_, _>>()?;
    let mut bits: Vec<u8> = digits.iter().flat_map(|d| (0..4).map(move |b| d >> b & 1)).collect();
    // CRC with x^8 + x^7 + x^6 + x^5 + x^3 + 1, worked over the data bits.
    const POLY: [u8; 9] = [1, 1, 1, 1, 0, 1, 0, 0, 1];
    let n = bits.len();
    let mut work = bits.clone();
    work.extend([0; 8]);
    for i in 0..n {
        if work[i] == 1 {
            for (j, p) in POLY.iter().enumerate() {
                work[i + j] ^= p;
            }
        }
    }
    bits.extend_from_slice(&work[n..]);
    let mut widths = String::from("31311331");
    for b in bits {
        widths.push_str(if b == 1 { "31" } else { "13" });
    }
    widths.push_str("331311313");
    Ok(modules(&widths))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widths(m: &[bool]) -> String {
        let mut out = String::new();
        let mut run = 1;
        for w in m.windows(2) {
            if w[0] == w[1] {
                run += 1;
            } else {
                out.push(char::from_digit(run, 10).unwrap());
                run = 1;
            }
        }
        out.push(char::from_digit(run, 10).unwrap());
        out
    }

    #[test]
    fn code11_adds_check_digits() {
        // "123-45": C = 5 (weights 1..6 from the right: 5+8+30+12+10+6 = 71, 71 % 11 = 5).
        let m = code11("123-45").unwrap();
        let w = widths(&m);
        assert!(w.starts_with("112211211121"));
        assert!(w.ends_with("21211111221"));
        assert!(m.first() == Some(&true) && m.last() == Some(&true));
        assert!(code11("12A").is_err());
    }

    #[test]
    fn msi_check_digit_is_luhn() {
        // 1234567 → check digit 4 (the usual MSI mod 10 example).
        let w = widths(&msi("1234567").unwrap());
        assert!(w.ends_with(&format!("{}121", "12211212")));
        assert!(msi("12a").is_err());
    }

    #[test]
    fn plessey_has_crc_and_frame() {
        let m = plessey("01234ABCD").unwrap();
        let w = widths(&m);
        assert!(w.starts_with("31311331"));
        assert!(w.ends_with("331311313"));
        // 8 start + 9 digits × 4 bits + 8 CRC bits, two elements each, + 9 stop elements.
        assert_eq!(w.len(), 8 + (9 * 4 + 8) * 2 + 9);
        assert!(plessey("12G").is_err());
    }
}
