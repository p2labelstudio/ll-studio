//! Printer command languages. Each encoder turns 1-bit page rasters into a complete job,
//! carrying media, darkness and speed settings to the printer itself.
use image::RgbaImage;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug, Default)]
pub enum Language {
    /// Choose from the printer driver name.
    #[default]
    Auto,
    /// Windows driver (any printer).
    Gdi,
    /// TSC printer language, used by TSC, 4BARCODE, Xprinter, Gprinter, Munbyn, Rollo …
    Tspl,
    /// Zebra programming language.
    Zpl,
    /// Epson ESC/POS raster, used by receipt and small label printers.
    EscPos,
    /// Dothantech's protocol (Weida / WePrint printers: DP and LD series, Detonger).
    Dothan,
    /// Niimbot label makers (D11, D110, B21, B1…). Experimental.
    Niimbot,
    /// Phomemo continuous mini printers (M02, T02…). Experimental.
    PhomemoMini,
    /// Phomemo gap-label printers (M110, M120, M220…). Experimental.
    PhomemoLabel,
    /// "Cat" thermal mini printers (GB01, MX05…). Experimental.
    Cat,
}
impl Language {
    pub const ALL: &'static [Self] = &[
        Self::Auto,
        Self::Gdi,
        Self::Tspl,
        Self::Zpl,
        Self::EscPos,
        Self::Dothan,
        Self::Niimbot,
        Self::PhomemoMini,
        Self::PhomemoLabel,
        Self::Cat,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Automatic",
            Self::Gdi => "Windows driver",
            Self::Tspl => "TSPL (TSC, Xprinter, 4BARCODE…)",
            Self::Zpl => "ZPL (Zebra)",
            Self::EscPos => "ESC/POS (receipt)",
            Self::Dothan => "Dothantech (Weida, WePrint, Detonger)",
            Self::Niimbot => "Niimbot (D11, B21, B1…) – experimental",
            Self::PhomemoMini => "Phomemo mini (M02, T02…) – experimental",
            Self::PhomemoLabel => "Phomemo labels (M110, M220…) – experimental",
            Self::Cat => "Cat printer (GB01, MX05…) – experimental",
        }
    }
    pub fn short(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Gdi => "Driver",
            Self::Tspl => "TSPL",
            Self::Zpl => "ZPL",
            Self::EscPos => "ESC/POS",
            Self::Dothan => "Dothantech",
            Self::Niimbot => "Niimbot",
            Self::PhomemoMini => "Phomemo",
            Self::PhomemoLabel => "Phomemo",
            Self::Cat => "Cat",
        }
    }
    /// Best language for a printer, from its driver and port names.
    pub fn detect(driver: &str, name: &str) -> Self {
        let text = format!("{driver} {name}").to_ascii_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
        // Bluetooth label makers advertise a model-number name.
        let model = name.trim().to_ascii_lowercase();
        let starts = |prefixes: &[&str]| {
            prefixes.iter().any(|p| {
                model
                    .strip_prefix(p)
                    .is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_alphabetic()))
            })
        };
        if has(&["dothan", "detonger", "weida", "weprint"]) || starts(&["ld", "dp", "wp"]) {
            return Self::Dothan;
        }
        // Niimbot names are the model then a separator: "D11_H-1234", "B21-…".
        let niimbot = ["d11", "d110", "d101", "b21", "b1", "b18", "b203", "b3s"]
            .iter()
            .any(|p| {
                model
                    .strip_prefix(p)
                    .is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_alphanumeric()))
            });
        if has(&["niimbot"]) || niimbot {
            return Self::Niimbot;
        }
        if starts(&["m110", "m120", "m200", "m220", "m221", "q30"])
            || has(&["phomemo m1", "phomemo m2"])
        {
            return Self::PhomemoLabel;
        }
        if has(&["phomemo"]) || starts(&["m02", "m03", "m04", "t02"]) {
            return Self::PhomemoMini;
        }
        if starts(&["gb0", "mx0", "mx1", "gt0", "yt0"]) || model.contains("cat printer") {
            return Self::Cat;
        }
        if has(&[
            "zebra",
            "zdesigner",
            "zd4",
            "zd6",
            "zt2",
            "zt4",
            "gk420",
            "gx420",
            "lp 2844",
        ]) {
            Self::Zpl
        } else if has(&[
            "tsc ",
            "tsc-",
            "tspl",
            "4barcode",
            "xprinter",
            "xp-",
            "gprinter",
            "munbyn",
            "rollo",
            "itpp",
            "hprt",
            "idprt",
            "beeprt",
            "polono",
            "jadens",
            "phomemo pm-",
            "tdp-",
            "ttp-",
        ]) {
            Self::Tspl
        } else if has(&[
            "pos-58", "pos58", "pos-80", "pos80", "-58-", "58mm", "80mm", "receipt", "tm-t",
            "everycom",
        ]) {
            Self::EscPos
        } else {
            Self::Gdi
        }
    }
}

#[derive(Clone, Debug)]
pub struct MediaSettings {
    pub width_mm: f32,
    pub height_mm: f32,
    pub gap_mm: f32,
    /// 1–15, the scale used by Weida and TSPL.
    pub darkness: u8,
    /// Inches per second; 0 keeps the printer's setting.
    pub speed: u8,
    pub dpi: u32,
    /// Feed the label upside down (TSPL DIRECTION 1 / ZPL ^POI).
    pub flip: bool,
}

/// Packs an RGBA page into rows of 1-bit pixels (MSB first), `true` meaning a dot.
/// Light pixels drop out; mid-greys use ordered dithering so logos keep their shading.
pub fn pack_bits(image: &RgbaImage) -> (Vec<u8>, usize) {
    const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    let row_bytes = (image.width() as usize).div_ceil(8);
    let mut out = vec![0u8; row_bytes * image.height() as usize];
    for (x, y, p) in image.enumerate_pixels() {
        let a = p[3] as u32;
        let lum = (p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000;
        let lum = (lum * a + 255 * (255 - a)) / 255;
        let dot = if lum < 64 {
            true
        } else if lum > 200 {
            false
        } else {
            let threshold = 64 + (BAYER[(y % 4) as usize][(x % 4) as usize] as u32 * 136) / 16;
            lum < threshold
        };
        if dot {
            out[y as usize * row_bytes + x as usize / 8] |= 0x80 >> (x % 8);
        }
    }
    (out, row_bytes)
}

/// TSPL job: one BITMAP + PRINT per page. TSPL bitmaps use 0 for a printed dot.
pub fn tspl(pages: &[RgbaImage], copies: u32, media: &MediaSettings) -> Vec<u8> {
    let mut out = Vec::new();
    let w = |out: &mut Vec<u8>, s: String| {
        out.extend(s.as_bytes());
        out.extend(b"\r\n");
    };
    // Inches: the original SIZE/GAP form. Many TSPL-compatible firmwares reject the "mm"
    // form and silently keep their previous label width, printing only part of the page.
    let inch = |v: f32| format!("{:.3}", v / 25.4);
    w(
        &mut out,
        format!("SIZE {},{}", inch(media.width_mm), inch(media.height_mm)),
    );
    w(&mut out, format!("GAP {},0", inch(media.gap_mm)));
    w(&mut out, format!("DIRECTION {},0", media.flip as u8));
    w(&mut out, "REFERENCE 0,0".into());
    // Clear any offset left by other software (as the vendor driver does each job).
    w(&mut out, "SHIFT 0".into());
    w(&mut out, format!("DENSITY {}", media.darkness.clamp(0, 15)));
    if media.speed > 0 {
        w(&mut out, format!("SPEED {}", media.speed.clamp(1, 14)));
    }
    w(&mut out, "SET TEAR ON".into());
    for page in pages {
        let (bits, row_bytes) = pack_bits(page);
        w(&mut out, "CLS".into());
        out.extend(format!("BITMAP 0,0,{row_bytes},{},0,", page.height()).as_bytes());
        out.extend(bits.iter().map(|b| !b));
        out.extend(b"\r\n");
        w(&mut out, format!("PRINT 1,{}", copies.max(1)));
    }
    out
}

/// ZPL job: ^GF graphic per page. ZPL darkness is 0–30.
pub fn zpl(pages: &[RgbaImage], copies: u32, media: &MediaSettings) -> Vec<u8> {
    let mut out = String::new();
    out.push_str(&format!(
        "~SD{:02}\n",
        (media.darkness.clamp(1, 15) as u32 * 2).min(30)
    ));
    for page in pages {
        let (bits, row_bytes) = pack_bits(page);
        let total = bits.len();
        out.push_str("^XA\n^LH0,0\n");
        out.push_str(&format!("^PW{}\n^LL{}\n", page.width(), page.height()));
        if media.flip {
            out.push_str("^POI\n");
        }
        if media.speed > 0 {
            out.push_str(&format!("^PR{}\n", media.speed.clamp(2, 14)));
        }
        out.push_str(&format!("^FO0,0^GFA,{total},{total},{row_bytes},"));
        for b in &bits {
            out.push_str(&format!("{b:02X}"));
        }
        out.push_str("^FS\n");
        out.push_str(&format!("^PQ{}\n^XZ\n", copies.max(1)));
    }
    out.into_bytes()
}

/// ESC/POS raster job (`GS v 0`), one band per page, with a partial cut between pages.
pub fn escpos(pages: &[RgbaImage], copies: u32, _media: &MediaSettings) -> Vec<u8> {
    let mut out = vec![0x1b, 0x40]; // initialise
    for page in pages {
        let (bits, row_bytes) = pack_bits(page);
        for _ in 0..copies.max(1) {
            // Bands of at most 255 rows keep older firmware happy.
            for (band, chunk) in bits.chunks(row_bytes * 255).enumerate() {
                let rows = chunk.len() / row_bytes;
                out.extend([0x1d, 0x76, 0x30, 0x00]);
                out.extend((row_bytes as u16).to_le_bytes());
                out.extend((rows as u16).to_le_bytes());
                out.extend(chunk);
                let _ = band;
            }
            out.extend([0x1b, 0x64, 0x03]); // feed 3 lines
            out.extend([0x1d, 0x56, 0x42, 0x00]); // partial cut
        }
    }
    out
}

/// Dothantech packets: `1F cmd len data checksum`. The length is one byte below 192,
/// else two (`C0|hi, lo`); the checksum is the inverted byte sum of cmd, len and data.
mod dothan_packet {
    pub fn varint(out: &mut Vec<u8>, v: usize) {
        let v = v.min(16383);
        if v < 192 {
            out.push(v as u8);
        } else {
            out.push(0xC0 | (v >> 8) as u8);
            out.push((v & 0xFF) as u8);
        }
    }
    pub fn framed(out: &mut Vec<u8>, cmd: u8, data: &[u8]) {
        let start = out.len();
        out.push(0x1F);
        out.push(cmd);
        varint(out, data.len());
        out.extend_from_slice(data);
        let sum = out[start + 1..].iter().fold(0u8, |a, b| a.wrapping_add(*b));
        out.push(!sum);
    }
}

/// Dothantech job (as WePrint sends it): per page a start packet, line width and line
/// count, then the rows. A row is `1F 2B skip len bytes` (leading blank bytes skipped,
/// trailing ones dropped); identical rows that follow are `1F 2E n-1`; blank rows are a
/// feed (`1B 4A n`). Pages end with packet 0x28. Bits set are printed dots.
///
/// Settings for [`dothan`].
#[derive(Clone, Copy, Debug, Default)]
pub struct DothanOptions {
    /// Print-head width in dots; wider pages are cropped.
    pub head_dots: Option<u32>,
    /// Darkness level in the printer's own range (0-based), sent as packet 0x43.
    pub density: Option<u8>,
    /// Which part of a too-wide page to keep.
    pub keep: Keep,
}

/// Part of a page wider than the head that is printed. WePrint keeps the right side
/// unless the printer reports centre or left alignment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Keep {
    Left,
    Centre,
    #[default]
    Right,
}

/// 1-bit rows with a plain threshold, as WePrint converts images: anti-aliased edges
/// become solid instead of a dither pattern, which thermal heads print poorly.
pub(crate) fn pack_threshold(image: &RgbaImage, threshold: u32) -> (Vec<u8>, usize) {
    let row_bytes = (image.width() as usize).div_ceil(8);
    let mut out = vec![0u8; row_bytes * image.height() as usize];
    for (x, y, p) in image.enumerate_pixels() {
        let a = p[3] as u32;
        let lum = (p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000;
        if (lum * a + 255 * (255 - a)) / 255 < threshold {
            out[y as usize * row_bytes + x as usize / 8] |= 0x80 >> (x % 8);
        }
    }
    (out, row_bytes)
}

/// `opts.head_dots` is the print-head width; wider pages keep their left edge (or the
/// centre) and are cropped to fit.
pub fn dothan(pages: &[RgbaImage], copies: u32, opts: DothanOptions) -> Vec<u8> {
    use dothan_packet::{framed, varint};
    let mut out = Vec::new();
    let mut key = 0usize;
    for page in pages {
        let (bits, src_row) = pack_threshold(page, 192);
        let width = opts
            .head_dots
            .map_or(page.width(), |h| h.min(page.width()).max(1));
        let excess = page.width() - width;
        let left = match opts.keep {
            Keep::Left => 0,
            Keep::Centre => excess / 2,
            Keep::Right => excess,
        };
        let row_bytes = (width as usize).div_ceil(8);
        // Rows shifted to the cropped window.
        let rows: Vec<Vec<u8>> = (0..page.height() as usize)
            .map(|y| {
                let src = &bits[y * src_row..(y + 1) * src_row];
                let mut row = vec![0u8; row_bytes];
                for x in 0..width as usize {
                    let sx = x + left as usize;
                    if src[sx / 8] & (0x80 >> (sx % 8)) != 0 {
                        row[x / 8] |= 0x80 >> (x % 8);
                    }
                }
                let used = row.iter().rposition(|b| *b != 0).map_or(0, |i| i + 1);
                row.truncate(used);
                row
            })
            .collect();
        for _ in 0..copies.max(1) {
            framed(
                &mut out,
                0x20,
                &[(key >> 8) as u8, key as u8, 0, 0, 0, 0, 0, 0],
            );
            key += 1;
            if let Some(d) = opts.density {
                framed(&mut out, 0x43, &[d]);
            }
            let mut v = Vec::new();
            varint(&mut v, row_bytes);
            framed(&mut out, 0x27, &v);
            v.clear();
            varint(&mut v, rows.len());
            framed(&mut out, 0x26, &v);
            let feed = |out: &mut Vec<u8>, mut n: usize| {
                while n > 0 {
                    let step = n.min(255);
                    out.extend([0x1B, 0x4A, step as u8]);
                    n -= step;
                }
            };
            let mut blank = 0usize;
            let mut y = 0;
            while y < rows.len() {
                let row = &rows[y];
                if row.is_empty() {
                    blank += 1;
                    y += 1;
                    continue;
                }
                feed(&mut out, blank);
                blank = 0;
                let skip = row.iter().position(|b| *b != 0).unwrap_or(0);
                out.extend([0x1F, 0x2B]);
                varint(&mut out, skip);
                varint(&mut out, row.len() - skip);
                out.extend_from_slice(&row[skip..]);
                let mut same = 0;
                while y + 1 + same < rows.len() && rows[y + 1 + same] == *row && same < 16383 {
                    same += 1;
                }
                if same > 0 {
                    out.extend([0x1F, 0x2E]);
                    varint(&mut out, same - 1);
                }
                y += 1 + same;
            }
            feed(&mut out, blank);
            framed(&mut out, 0x28, &[]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;
    fn page() -> RgbaImage {
        let mut img = RgbaImage::from_pixel(16, 2, Rgba([255, 255, 255, 255]));
        img.put_pixel(0, 0, Rgba([0, 0, 0, 255]));
        img.put_pixel(9, 1, Rgba([0, 0, 0, 255]));
        img
    }
    fn media() -> MediaSettings {
        MediaSettings {
            width_mm: 50.,
            height_mm: 15.,
            gap_mm: 3.,
            darkness: 9,
            speed: 4,
            dpi: 203,
            flip: false,
        }
    }
    #[test]
    fn packs_dots_msb_first() {
        let (bits, row) = pack_bits(&page());
        assert_eq!(row, 2);
        assert_eq!(bits, vec![0x80, 0, 0, 0x40]);
    }
    #[test]
    fn tspl_carries_media_darkness_and_inverted_bitmap() {
        let job = tspl(&[page()], 3, &media());
        let text = String::from_utf8_lossy(&job);
        assert!(
            text.starts_with("SIZE 1.969,0.591\r\nGAP 0.118,0\r\n"),
            "{text}"
        );
        assert!(text.contains("SHIFT 0\r\n"));
        assert!(text.contains("DENSITY 9\r\n") && text.contains("SPEED 4\r\n"));
        assert!(text.contains("BITMAP 0,0,2,2,0,"));
        assert!(text.trim_end().ends_with("PRINT 1,3"));
        let start = job.windows(9).position(|w| w == b"BITMAP 0,").unwrap();
        let data = job[start..].iter().position(|b| *b == b',').unwrap();
        let comma = job[start..]
            .iter()
            .enumerate()
            .filter(|(_, b)| **b == b',')
            .nth(4)
            .unwrap()
            .0;
        let _ = data;
        assert_eq!(
            &job[start + comma + 1..start + comma + 5],
            &[0x7f, 0xff, 0xff, 0xbf]
        );
    }
    #[test]
    fn dothan_frames_rows_repeats_and_feeds() {
        // 16 × 4: row 0 has a dot at x=9, rows 1–2 repeat it, row 3 is blank.
        let mut img = RgbaImage::from_pixel(16, 4, Rgba([255, 255, 255, 255]));
        for y in 0..3 {
            img.put_pixel(9, y, Rgba([0, 0, 0, 255]));
        }
        let job = dothan(&[img], 1, DothanOptions::default());
        // Start packet: 1F 20 08 <8 bytes> checksum.
        assert_eq!(&job[..3], &[0x1F, 0x20, 0x08]);
        let sum = job[1..11].iter().fold(0u8, |a, b| a.wrapping_add(*b));
        assert_eq!(job[11], !sum);
        let rest = &job[12..];
        assert_eq!(&rest[..4], &[0x1F, 0x27, 0x01, 0x02]); // 2 bytes per line
        assert_eq!(&rest[5..9], &[0x1F, 0x26, 0x01, 0x04]); // 4 lines
                                                            // Row: skip 1 byte, 1 byte of data (0x40), then 2 repeats (n-1 = 1), then a feed.
        assert_eq!(&rest[10..15], &[0x1F, 0x2B, 0x01, 0x01, 0x40]);
        assert_eq!(&rest[15..18], &[0x1F, 0x2E, 0x01]);
        assert_eq!(&rest[18..21], &[0x1B, 0x4A, 0x01]);
        assert_eq!(&rest[21..24], &[0x1F, 0x28, 0x00]);
        assert_eq!(rest.len(), 25);
        // Cropping to a narrower head keeps the centre.
        let narrow = dothan(
            &[page()],
            1,
            DothanOptions {
                head_dots: Some(8),
                keep: Keep::Centre,
                ..Default::default()
            },
        );
        assert!(narrow.windows(4).any(|w| w == [0x1F, 0x27, 0x01, 0x01]));
    }

    #[test]
    fn zpl_uses_hex_graphic_and_darkness() {
        let job = String::from_utf8(zpl(&[page()], 2, &media())).unwrap();
        assert!(job.starts_with("~SD18\n^XA"));
        assert!(job.contains("^GFA,4,4,2,80000040^FS"));
        assert!(job.contains("^PQ2"));
    }
    #[test]
    fn escpos_raster_header() {
        let job = escpos(&[page()], 1, &media());
        assert_eq!(&job[..8], &[0x1b, 0x40, 0x1d, 0x76, 0x30, 0, 2, 0]);
    }
    #[test]
    fn detects_languages_from_driver_names() {
        assert_eq!(Language::detect("4BARCODE 4B-2054N", ""), Language::Tspl);
        assert_eq!(
            Language::detect("Direct", "LD0801-Y412623750"),
            Language::Dothan
        );
        assert_eq!(Language::detect("Direct", "D11_H-B812"), Language::Niimbot);
        assert_eq!(Language::detect("Direct", "M110"), Language::PhomemoLabel);
        assert_eq!(Language::detect("Direct", "M02 Pro"), Language::PhomemoMini);
        assert_eq!(Language::detect("Direct", "GB03"), Language::Cat);
        assert_eq!(Language::detect("Label XP-D463B", ""), Language::Tspl);
        assert_eq!(Language::detect("ZDesigner GK420d", ""), Language::Zpl);
        assert_eq!(
            Language::detect("Everycom-58-Series Driver", ""),
            Language::EscPos
        );
        assert_eq!(
            Language::detect("Microsoft IPP Class Driver", "Brother"),
            Language::Gdi
        );
    }
}
