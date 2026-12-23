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

/// What the printer does once a label is printed. Label printers with a cutter or a peeler
/// (dispenser) need to be told; everyone else tears labels off at the tear bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Finish {
    /// Stop at the tear bar.
    #[default]
    Tear,
    /// Peel the backing off and present each label (a peeler or dispenser).
    Peel,
    /// Cut with the cutter: after every `cut_every` labels.
    Cut,
    /// Cut once, after the last label of the job.
    CutAtEnd,
    /// Rewind printed labels onto the take-up spindle.
    Rewind,
}
impl Finish {
    pub const ALL: &'static [Self] = &[Self::Tear, Self::Peel, Self::Cut, Self::CutAtEnd, Self::Rewind];
    pub fn label(self) -> &'static str {
        match self {
            Self::Tear => "Tear off",
            Self::Peel => "Peel off (dispenser)",
            Self::Cut => "Cut (cutter)",
            Self::CutAtEnd => "Cut at the end of the job",
            Self::Rewind => "Rewind",
        }
    }
}

/// How the printer finds where one label ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sensing {
    /// A gap between die-cut labels (or holes).
    #[default]
    Gap,
    /// A black mark printed on the back of the roll.
    Mark,
    /// Continuous paper: the label length alone.
    Continuous,
}
impl Sensing {
    pub const ALL: &'static [Self] = &[Self::Gap, Self::Mark, Self::Continuous];
    pub fn label(self) -> &'static str {
        match self {
            Self::Gap => "Gap between labels",
            Self::Mark => "Black mark",
            Self::Continuous => "Continuous roll",
        }
    }
}

/// Direct thermal labels darken by heat; thermal transfer prints through a ribbon (ZPL).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaType {
    /// Keep the printer's own setting.
    #[default]
    Printer,
    Direct,
    Transfer,
}
impl MediaType {
    pub const ALL: &'static [Self] = &[Self::Printer, Self::Direct, Self::Transfer];
    pub fn label(self) -> &'static str {
        match self {
            Self::Printer => "As set on the printer",
            Self::Direct => "Direct thermal (no ribbon)",
            Self::Transfer => "Thermal transfer (ribbon)",
        }
    }
}

/// The printer's finishing and media settings, kept per printer (`Profile::output`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Output {
    pub finish: Finish,
    /// With `Finish::Cut`: labels between cuts (1 = every label).
    pub cut_every: u32,
    pub sensing: Sensing,
    /// With `Sensing::Mark`: the black mark's height in mm.
    pub mark_mm: f32,
    pub media_type: MediaType,
    /// ZPL: pictures as plain digits, for a printer that prints rubbish from the short form.
    pub plain: bool,
}
impl Default for Output {
    fn default() -> Self {
        Self { finish: Finish::Tear, cut_every: 1, sensing: Sensing::Gap, mark_mm: 3., media_type: MediaType::Printer, plain: false }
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
    /// Cutter, peeler, label sensing and media type.
    pub output: Output,
    /// A long run goes out in parts: labels printed by the parts before this one…
    pub before: u32,
    /// …and whether another part follows, so the last cut waits for it.
    pub more: bool,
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
    let o = media.output;
    match o.sensing {
        Sensing::Gap => w(&mut out, format!("GAP {},0", inch(media.gap_mm))),
        Sensing::Mark => w(&mut out, format!("BLINE {},0", inch(o.mark_mm.max(0.5)))),
        Sensing::Continuous => w(&mut out, "GAP 0,0".into()),
    }
    w(&mut out, format!("DIRECTION {},0", media.flip as u8));
    w(&mut out, "REFERENCE 0,0".into());
    // Clear any offset left by other software (as the vendor driver does each job).
    w(&mut out, "SHIFT 0".into());
    w(&mut out, format!("DENSITY {}", media.darkness.clamp(0, 15)));
    if media.speed > 0 {
        w(&mut out, format!("SPEED {}", media.speed.clamp(1, 14)));
    }
    match o.finish {
        Finish::Tear | Finish::Rewind => {
            w(&mut out, "SET PEEL OFF".into());
            w(&mut out, "SET CUTTER OFF".into());
            w(&mut out, format!("SET TEAR {}", if o.finish == Finish::Tear { "ON" } else { "OFF" }));
        }
        Finish::Peel => {
            w(&mut out, "SET CUTTER OFF".into());
            w(&mut out, "SET PEEL ON".into());
        }
        Finish::Cut => {
            w(&mut out, "SET PEEL OFF".into());
            // Told again in the middle of a group, the printer would start counting anew.
            if media.before % u32::from(o.cut_every.max(1)) == 0 {
                w(&mut out, format!("SET CUTTER {}", o.cut_every.clamp(1, 65535)));
            }
        }
        Finish::CutAtEnd => {
            w(&mut out, "SET PEEL OFF".into());
            // Only the last part of a long run ends it.
            w(&mut out, format!("SET CUTTER {}", if media.more { "OFF" } else { "BATCH" }));
        }
    }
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

/// Picture rows in the short form every ZPL II printer reads: a letter for how often the next
/// digit repeats, `,` for "the rest is blank", `!` for "the rest is black" and `:` for "the
/// same as the row above". A label shrinks to a tenth or less, so it is sent faster.
fn shorten(bits: &[u8], row_bytes: usize, out: &mut String) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut above: Option<&[u8]> = None;
    for row in bits.chunks(row_bytes) {
        if above == Some(row) {
            out.push(':');
            continue;
        }
        above = Some(row);
        let digits: Vec<u8> = row.iter().flat_map(|b| [HEX[usize::from(b >> 4)], HEX[usize::from(b & 15)]]).collect();
        // What the row ends with: blank and black have a sign of their own.
        let last = digits.last().copied().unwrap_or(b'0');
        let tail = if matches!(last, b'0' | b'F') { digits.iter().rev().take_while(|d| **d == last).count() } else { 0 };
        let mut at = 0;
        while at < digits.len() - tail {
            let digit = digits[at];
            let mut n = digits[at..digits.len() - tail].iter().take_while(|d| **d == digit).count();
            at += n;
            while n > 0 {
                let twenties = (n / 20).min(20);
                let ones = if twenties == 20 { 0 } else { n % 20 };
                if n > 2 && twenties > 0 {
                    out.push(char::from(b'f' + twenties as u8));
                }
                if n > 2 && ones > 0 {
                    out.push(char::from(b'F' + ones as u8));
                }
                out.push(char::from(digit));
                n -= if n > 2 { twenties * 20 + ones } else { 1 };
            }
        }
        if tail > 0 {
            out.push(if last == b'0' { ',' } else { '!' });
        }
    }
}

/// ZPL job: ^GF graphic per page. ZPL darkness is 0–30.
pub fn zpl(pages: &[RgbaImage], copies: u32, media: &MediaSettings) -> Vec<u8> {
    let mut out = String::new();
    out.push_str(&format!(
        "~SD{:02}\n",
        (media.darkness.clamp(1, 15) as u32 * 2).min(30)
    ));
    let o = media.output;
    let mut printed = media.before;
    for (i, page) in pages.iter().enumerate() {
        let (bits, row_bytes) = pack_bits(page);
        let total = bits.len();
        out.push_str("^XA\n^LH0,0\n");
        match o.sensing {
            Sensing::Gap => out.push_str("^MNY\n"),
            Sensing::Mark => out.push_str("^MNM\n"),
            Sensing::Continuous => out.push_str("^MNN\n"),
        }
        match o.media_type {
            MediaType::Printer => {}
            MediaType::Direct => out.push_str("^MTD\n"),
            MediaType::Transfer => out.push_str("^MTT\n"),
        }
        // The cutter cuts after a format's labels; ^PQ's second value cuts every N within it.
        // Across pages, only the formats that end a group of N (or the last one) cut.
        let last = i + 1 == pages.len() && !media.more;
        printed += copies.max(1);
        let mode = match o.finish {
            Finish::Tear => 'T',
            Finish::Peel => 'P',
            Finish::Rewind => 'R',
            Finish::Cut if copies > 1 || printed % o.cut_every.max(1) == 0 || last => 'C',
            Finish::CutAtEnd if last => 'C',
            Finish::Cut | Finish::CutAtEnd => 'T',
        };
        out.push_str(&format!("^MM{mode}\n"));
        out.push_str(&format!("^PW{}\n^LL{}\n", page.width(), page.height()));
        // The printer keeps the last orientation it was told, so it is always sent.
        out.push_str(if media.flip { "^POI\n" } else { "^PON\n" });
        if media.speed > 0 {
            out.push_str(&format!("^PR{}\n", media.speed.clamp(2, 14)));
        }
        out.push_str(&format!("^FO0,0^GFA,{total},{total},{row_bytes},"));
        if o.plain {
            for b in &bits {
                out.push_str(&format!("{b:02X}"));
            }
        } else {
            shorten(&bits, row_bytes, &mut out);
        }
        out.push_str("^FS\n");
        let quantity = match o.finish {
            Finish::Cut if copies > 1 => format!("^PQ{},{},0,N\n", copies, o.cut_every.max(1)),
            // Several copies of the last page, cut only once at the end.
            Finish::CutAtEnd if last && copies > 1 => format!("^PQ{},0,0,Y\n", copies),
            _ => format!("^PQ{}\n", copies.max(1)),
        };
        out.push_str(&quantity);
        out.push_str("^XZ\n");
    }
    out.into_bytes()
}

/// ESC/POS raster job (`GS v 0`), one band per page, with a partial cut between pages.
pub fn escpos(pages: &[RgbaImage], copies: u32, media: &MediaSettings) -> Vec<u8> {
    let mut out = vec![0x1b, 0x40]; // initialise
    let o = media.output;
    // A run in parts counts on from the part before; only the last part has an end.
    let mut n = media.before;
    let end = (!media.more).then_some(media.before + pages.len() as u32 * copies.max(1));
    // How pictures are sent to a Zebra says nothing about cutting.
    let untouched = Output { plain: false, ..o } == Output::default();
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
            n += 1;
            // Receipt printers cut by default (between labels); the printer's finish decides.
            let cut = match o.finish {
                Finish::Cut => n % o.cut_every.max(1) == 0 || Some(n) == end,
                Finish::CutAtEnd => Some(n) == end,
                Finish::Tear | Finish::Peel | Finish::Rewind => false,
            };
            if cut || untouched {
                out.extend([0x1d, 0x56, 0x42, 0x00]); // partial cut
            }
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
            output: Default::default(),
            before: 0,
            more: false,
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

    /// What a printer makes of the short form.
    fn expand(short: &str, row_bytes: usize) -> String {
        let (mut out, mut row, mut above, mut n) = (String::new(), String::new(), String::new(), 0usize);
        for c in short.chars() {
            match c {
                'G'..='Y' => n += c as usize - 'F' as usize,
                'g'..='z' => n += (c as usize - 'f' as usize) * 20,
                ':' => row = above.clone(),
                ',' | '!' => row.extend(std::iter::repeat_n(if c == ',' { '0' } else { 'F' }, row_bytes * 2 - row.len())),
                _ => {
                    row.extend(std::iter::repeat_n(c, n.max(1)));
                    n = 0;
                }
            }
            if row.len() == row_bytes * 2 {
                out += &row;
                above = std::mem::take(&mut row);
            }
        }
        assert!(row.is_empty() && n == 0, "every row is complete");
        out
    }

    #[test]
    fn the_short_zpl_picture_is_the_same_picture() {
        let row_bytes = 27;
        let mut bits = vec![0u8; row_bytes * 3];
        bits.extend([0xffu8; 27]);
        bits.extend((0..27u8).map(|i| i.wrapping_mul(37)));
        bits.extend((0..27u8).map(|i| i.wrapping_mul(37)));
        bits.extend((0..27).map(|i| if i < 26 { 0x11 } else { 0x10 }));
        bits.extend((0..27).map(|i| if i < 13 { 0xff } else { 0x0f }));
        let mut short = String::new();
        shorten(&bits, row_bytes, &mut short);
        let plain: String = bits.iter().map(|b| format!("{b:02X}")).collect();
        assert_eq!(expand(&short, row_bytes), plain);
        assert!(short.len() < plain.len() / 3, "{} of {}", short.len(), plain.len());
        // A 4 × 6 inch label with a little text on it.
        let mut long = String::new();
        let wide = [vec![0u8; 102 * 900], vec![0x3c; 102 * 40], vec![0u8; 102 * 278]].concat();
        shorten(&wide, 102, &mut long);
        assert_eq!(expand(&long, 102).len(), wide.len() * 2);
        assert!(long.len() < 2500, "{}", long.len());
        let mut plain = media();
        plain.output.plain = true;
        assert!(zpl(&[page()], 1, &plain).len() > zpl(&[page()], 1, &media()).len());
    }

    #[test]
    fn receipt_and_label_printers_cut_a_run_in_parts_like_one_run() {
        let cuts = |bytes: &[u8]| bytes.windows(4).filter(|w| *w == [0x1d, 0x56, 0x42, 0x00]).count();
        for (finish, every) in [(Finish::CutAtEnd, 1), (Finish::Cut, 1), (Finish::Cut, 3), (Finish::Tear, 1)] {
            let mut m = media();
            (m.output.finish, m.output.cut_every) = (finish, every);
            let pages = vec![page(); 7];
            let whole = cuts(&escpos(&pages, 1, &m));
            (m.before, m.more) = (0, true);
            let mut parts = cuts(&escpos(&pages[..4], 1, &m));
            (m.before, m.more) = (4, false);
            parts += cuts(&escpos(&pages[4..], 1, &m));
            assert_eq!(parts, whole, "{finish:?} every {every}");
        }
        // Reliable sending is about pictures: labels are still cut apart.
        let mut m = media();
        m.output.plain = true;
        assert_eq!(cuts(&escpos(&[page(), page()], 1, &m)), 2);
        m.output.finish = Finish::CutAtEnd;
        m.more = true;
        assert!(String::from_utf8_lossy(&tspl(&[page()], 1, &m)).contains("SET CUTTER OFF"));
        m.more = false;
        assert!(String::from_utf8_lossy(&tspl(&[page()], 1, &m)).contains("SET CUTTER BATCH"));
    }

    #[test]
    fn a_run_in_parts_is_cut_like_one_run() {
        let mut m = media();
        m.output.finish = Finish::CutAtEnd;
        m.more = true;
        assert!(!String::from_utf8(zpl(&[page()], 1, &m)).unwrap().contains("^MMC"));
        m.more = false;
        assert!(String::from_utf8(zpl(&[page()], 1, &m)).unwrap().contains("^MMC"));
        // Cut every 3: the second part starts at the third label.
        (m.output.finish, m.output.cut_every, m.before, m.more) = (Finish::Cut, 3, 2, true);
        assert_eq!(String::from_utf8(zpl(&[page(), page()], 1, &m)).unwrap().matches("^MMC").count(), 1);
    }

    #[test]
    fn cutter_and_black_mark_reach_tspl_and_zpl() {
        let mut m = media();
        m.output = Output { finish: Finish::Cut, cut_every: 3, sensing: Sensing::Mark, mark_mm: 4., media_type: MediaType::Transfer, plain: false };
        let pages = vec![page(), page()];
        let t = String::from_utf8_lossy(&tspl(&pages, 1, &m)).to_string();
        assert!(t.contains("SET CUTTER 3") && t.contains("BLINE 0.157,0") && !t.contains("GAP 0.118"));
        let z = String::from_utf8(zpl(&pages, 2, &m)).unwrap();
        assert!(z.contains("^MNM") && z.contains("^MTT") && z.contains("^MMC") && z.contains("^PQ2,3,0,N"));
        m.output.finish = Finish::CutAtEnd;
        let z = String::from_utf8(zpl(&pages, 1, &m)).unwrap();
        let first = z.split("^XZ").next().unwrap();
        assert!(first.contains("^MMT"), "only the last label cuts");
        assert!(z.rsplit("^XA").next().unwrap().contains("^MMC"));
    }

    #[test]
    fn receipt_printers_cut_only_where_asked() {
        let mut m = media();
        let pages = vec![page(), page()];
        let cuts = |bytes: Vec<u8>| bytes.windows(4).filter(|w| *w == [0x1d, 0x56, 0x42, 0x00]).count();
        assert_eq!(cuts(escpos(&pages, 1, &m)), 2, "as before: a cut after each label");
        m.output.finish = Finish::CutAtEnd;
        assert_eq!(cuts(escpos(&pages, 1, &m)), 1);
        m.output.finish = Finish::Peel;
        assert_eq!(cuts(escpos(&pages, 1, &m)), 0);
    }

    #[test]
    fn zpl_uses_hex_graphic_and_darkness() {
        let job = String::from_utf8(zpl(&[page()], 2, &media())).unwrap();
        assert!(job.starts_with("~SD18\n^XA"));
        assert!(job.contains("^GFA,4,4,2,8,004,^FS"));
        assert!(job.contains("^PQ2"));
        let mut long = media();
        long.output.plain = true;
        assert!(String::from_utf8(zpl(&[page()], 2, &long)).unwrap().contains("^GFA,4,4,2,80000040^FS"));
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
