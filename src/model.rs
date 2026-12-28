use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const PRESETS: &[(&str, f32, f32)] = &[
    ("15 × 50 mm", 15., 50.),
    ("50 × 15 mm", 50., 15.),
    ("4 × 6 inches", 101.6, 152.4),
    ("2 × 1 inches", 50.8, 25.4),
    ("40 × 30 mm", 40., 30.),
    ("50 × 30 mm", 50., 30.),
    ("60 × 40 mm", 60., 40.),
    ("100 × 150 mm", 100., 150.),
    ("110 × 15 mm", 110., 15.),
    ("A4", 210., 297.),
    ("A5", 148., 210.),
    ("Letter", 215.9, 279.4),
];

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub enum Kind {
    Text,
    Qr,
    Barcode,
    Image,
    Logo,
    Rectangle,
    Line,
    Table,
    Time,
    ArcText,
}
impl Kind {
    pub fn label(&self) -> &'static str {
        match self {
            Kind::Text => "Text",
            Kind::Qr => "QR code",
            Kind::Barcode => "Barcode",
            Kind::Image => "Image",
            Kind::Logo => "Logo",
            Kind::Rectangle => "Shape",
            Kind::Line => "Line",
            Kind::Table => "Table",
            Kind::Time => "Date/time",
            Kind::ArcText => "Arc text",
        }
    }
    pub fn is_text(&self) -> bool {
        matches!(self, Kind::Text | Kind::Time | Kind::ArcText)
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug, Default)]
pub enum BarcodeFormat {
    #[default]
    Code128,
    Code39,
    Itf25,
    Ean13,
    Ean8,
    UpcA,
    UpcE,
    Codabar,
    Itf14,
    Code93,
    DataMatrix,
    Pdf417,
    Aztec,
    /// GS1-128: Code 128 with GS1 Application Identifiers, typed as "(01)…(10)…".
    Gs1_128,
    /// GS1 DataMatrix: Data Matrix with GS1 Application Identifiers.
    Gs1DataMatrix,
    /// Code 11 (USD-8): digits and "-", for telecom equipment labels.
    Code11,
    /// MSI (Modified Plessey): digits, for shelf labels and stock.
    Msi,
    /// Plessey: hexadecimal digits, for older library and shelf systems.
    Plessey,
    /// GS1 DataBar Omnidirectional: a GTIN (13 or 14 digits) on fresh food and coupons.
    DataBar,
    /// GS1 DataBar Limited: a smaller GTIN symbol (indicator digit 0 or 1) for small items.
    DataBarLimited,
    /// GS1 DataBar Expanded: GS1 elements ("(01)…(3103)…(17)…") for weight and dates.
    DataBarExpanded,
    /// MicroPDF417: a small stacked code for little labels.
    MicroPdf417,
    /// MaxiCode: the fixed-size hexagon code on parcel labels (mode 4, any text).
    MaxiCode,
}
impl BarcodeFormat {
    pub const ALL: &'static [Self] = &[
        Self::Code128,
        Self::Code39,
        Self::Itf25,
        Self::Ean13,
        Self::Ean8,
        Self::UpcA,
        Self::UpcE,
        Self::Codabar,
        Self::Itf14,
        Self::Code93,
        Self::DataMatrix,
        Self::Pdf417,
        Self::Aztec,
        Self::Gs1_128,
        Self::Gs1DataMatrix,
        Self::Code11,
        Self::Msi,
        Self::Plessey,
        Self::DataBar,
        Self::DataBarLimited,
        Self::DataBarExpanded,
        Self::MicroPdf417,
        Self::MaxiCode,
    ];
    pub fn label(&self) -> &'static str {
        match self {
            Self::Code128 => "Code 128",
            Self::Code39 => "Code 39",
            Self::Itf25 => "ITF-25",
            Self::Ean13 => "EAN-13",
            Self::Ean8 => "EAN-8",
            Self::UpcA => "UPC-A",
            Self::UpcE => "UPC-E",
            Self::Codabar => "Codabar",
            Self::Itf14 => "ITF-14",
            Self::Code93 => "Code 93",
            Self::DataMatrix => "Data Matrix",
            Self::Pdf417 => "PDF417",
            Self::Aztec => "Aztec",
            Self::Gs1_128 => "GS1-128",
            Self::Gs1DataMatrix => "GS1 DataMatrix",
            Self::Code11 => "Code 11",
            Self::Msi => "MSI",
            Self::Plessey => "Plessey",
            Self::DataBar => "GS1 DataBar",
            Self::DataBarLimited => "GS1 DataBar Limited",
            Self::DataBarExpanded => "GS1 DataBar Expanded",
            Self::MicroPdf417 => "MicroPDF417",
            Self::MaxiCode => "MaxiCode",
        }
    }
    pub fn is_2d(&self) -> bool {
        matches!(self, Self::DataMatrix | Self::Pdf417 | Self::Aztec | Self::Gs1DataMatrix | Self::MicroPdf417 | Self::MaxiCode)
    }
    /// Content is GS1 element strings ("(01)09501101530003(17)261231").
    pub fn is_gs1(&self) -> bool {
        matches!(self, Self::Gs1_128 | Self::Gs1DataMatrix | Self::DataBarExpanded)
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug, Default)]
pub enum QrEcc {
    L,
    #[default]
    M,
    Q,
    H,
}
impl QrEcc {
    pub const ALL: &'static [Self] = &[Self::L, Self::M, Self::Q, Self::H];
    pub fn label(&self) -> &'static str {
        match self {
            Self::L => "L",
            Self::M => "M",
            Self::Q => "Q",
            Self::H => "H",
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// Reference point that a foreign template positions an object by. Label Studio itself
/// stores top-left geometry; the anchor is kept so text grows from the same point.
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug, Default)]
pub enum Anchor {
    #[default]
    TopLeft,
    TopCenter,
    TopRight,
    CenterLeft,
    Center,
    CenterRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}
impl Anchor {
    pub fn from_index(i: u8) -> Self {
        match i {
            1 => Self::TopCenter,
            2 => Self::TopRight,
            3 => Self::CenterLeft,
            4 => Self::Center,
            5 => Self::CenterRight,
            6 => Self::BottomLeft,
            7 => Self::BottomCenter,
            8 => Self::BottomRight,
            _ => Self::TopLeft,
        }
    }
    /// Fractions of the box (0, 0.5 or 1) where the anchor sits.
    pub fn fractions(self) -> (f32, f32) {
        let i = self as u8;
        ((i % 3) as f32 / 2., (i / 3) as f32 / 2.)
    }
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug, Default)]
pub enum ShapeKind {
    #[default]
    Rectangle,
    RoundedRectangle,
    Ellipse,
    Triangle,
    Chevron,
    Arrow,
    /// A decorative outline drawn by its style (see `borders`).
    Border(crate::borders::BorderStyle),
}
impl ShapeKind {
    pub const ALL: &'static [Self] = &[
        Self::Rectangle,
        Self::RoundedRectangle,
        Self::Ellipse,
        Self::Triangle,
        Self::Chevron,
        Self::Arrow,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Rectangle => "Rectangle",
            Self::RoundedRectangle => "Rounded rectangle",
            Self::Ellipse => "Ellipse",
            Self::Triangle => "Triangle",
            Self::Chevron => "Chevron",
            Self::Arrow => "Arrow",
            Self::Border(style) => style.name(),
        }
    }
}

/// Where text sits in the height of its box.
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug, Default)]
pub enum VAlign {
    #[default]
    Top,
    Middle,
    Bottom,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct TextStyle {
    /// Font family; empty uses the application default.
    #[serde(default)]
    pub family: String,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub align: Align,
    /// Wrap words to the object width (paragraph text).
    #[serde(default)]
    pub wrap: bool,
    /// Shrink text horizontally when a line is wider than the object.
    #[serde(default = "yes")]
    pub fit: bool,
    /// Horizontal glyph scale (1.0 = normal); condensed printer fonts use less than 1.
    #[serde(default = "one")]
    pub width_scale: f32,
    #[serde(default)]
    pub valign: VAlign,
    /// White text on a black box (banners such as FRAGILE).
    #[serde(default)]
    pub inverse: bool,
}
impl Default for TextStyle {
    fn default() -> Self {
        Self {
            family: String::new(),
            bold: false,
            italic: false,
            align: Align::Left,
            wrap: false,
            fit: true,
            width_scale: 1.,
            valign: VAlign::Top,
            inverse: false,
        }
    }
}
fn one() -> f32 {
    1.
}

/// Image bytes kept inside the document so templates stay portable.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct EmbeddedImage {
    /// Content value the bytes belong to (normally the original path).
    pub source: String,
    #[serde(with = "base64_bytes")]
    pub bytes: Vec<u8>,
}

/// How an image becomes black and white for a thermal printer.
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug, Default)]
pub enum ImageMode {
    /// As drawn; the printer rounds greys itself.
    #[default]
    Original,
    /// Black where darker than `level`: logos, line art, text.
    Threshold,
    /// Error-diffusion dots that keep the tones of photos.
    Dither,
    /// A regular dot screen: even greys and gradients.
    Dots,
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct ImageLook {
    pub mode: ImageMode,
    /// Threshold for black (0–255): higher prints more black.
    pub level: u8,
    /// -100…100.
    pub brightness: i8,
    /// -100…100.
    pub contrast: i8,
    pub invert: bool,
}
impl Default for ImageLook {
    fn default() -> Self {
        Self {
            mode: ImageMode::Original,
            level: 128,
            brightness: 0,
            contrast: 0,
            invert: false,
        }
    }
}
impl ImageLook {
    /// Picks dithering for photos and a plain threshold for graphics, from how much of
    /// the image is mid-grey.
    pub fn suggest(img: &image::DynamicImage) -> Self {
        let small = img.thumbnail(96, 96).to_luma_alpha8();
        let total = small.pixels().filter(|p| p[1] > 32).count().max(1);
        let mid = small
            .pixels()
            .filter(|p| p[1] > 32 && (60..=195).contains(&p[0]))
            .count();
        let mode = if mid * 5 > total {
            ImageMode::Dither
        } else {
            ImageMode::Threshold
        };
        Self {
            mode,
            ..Self::default()
        }
    }

    /// Applies the look to an image already at print size: black dots on transparent.
    pub fn apply(&self, img: &mut image::RgbaImage) {
        if self.mode == ImageMode::Original {
            return;
        }
        let (w, h) = (img.width() as usize, img.height() as usize);
        let contrast = (100. + self.contrast.clamp(-100, 100) as f32) / 100.;
        let contrast = contrast * contrast;
        let bright = self.brightness.clamp(-100, 100) as f32 * 1.28;
        let mut lum: Vec<f32> = img
            .pixels()
            .map(|p| {
                let a = p[3] as f32 / 255.;
                let l = (p[0] as f32 * 0.299 + p[1] as f32 * 0.587 + p[2] as f32 * 0.114) * a
                    + 255. * (1. - a);
                let l = (l - 128.) * contrast + 128. + bright;
                let l = l.clamp(0., 255.);
                if self.invert {
                    255. - l
                } else {
                    l
                }
            })
            .collect();
        let level = self.level as f32;
        let mut black = vec![false; w * h];
        match self.mode {
            ImageMode::Threshold => {
                for (b, l) in black.iter_mut().zip(&lum) {
                    *b = *l < level;
                }
            }
            ImageMode::Dots => {
                // 8×8 ordered (Bayer) screen.
                const BAYER: [u8; 64] = [
                    0, 32, 8, 40, 2, 34, 10, 42, 48, 16, 56, 24, 50, 18, 58, 26, 12, 44, 4, 36, 14,
                    46, 6, 38, 60, 28, 52, 20, 62, 30, 54, 22, 3, 35, 11, 43, 1, 33, 9, 41, 51, 19,
                    59, 27, 49, 17, 57, 25, 15, 47, 7, 39, 13, 45, 5, 37, 63, 31, 55, 23, 61, 29,
                    53, 21,
                ];
                // `level` shifts the screen the way it shifts a threshold: higher is darker.
                let shift = level - 128.;
                for (i, (b, l)) in black.iter_mut().zip(&lum).enumerate() {
                    let cell = BAYER[(i / w % 8) * 8 + i % w % 8] as f32;
                    *b = *l - shift < (cell + 0.5) * 4.;
                }
            }
            _ => {
                // Floyd–Steinberg, serpentine.
                for y in 0..h {
                    let right = y % 2 == 0;
                    for i in 0..w {
                        let x = if right { i } else { w - 1 - i };
                        let at = y * w + x;
                        let old = lum[at];
                        let new = if old < level { 0. } else { 255. };
                        black[at] = new == 0.;
                        let err = old - new;
                        let mut spread = |dx: isize, dy: usize, f: f32| {
                            let nx = x as isize + if right { dx } else { -dx };
                            if nx >= 0 && (nx as usize) < w && y + dy < h {
                                lum[(y + dy) * w + nx as usize] += err * f;
                            }
                        };
                        spread(1, 0, 7. / 16.);
                        spread(-1, 1, 3. / 16.);
                        spread(0, 1, 5. / 16.);
                        spread(1, 1, 1. / 16.);
                    }
                }
            }
        }
        for (p, b) in img.pixels_mut().zip(black) {
            *p = if b {
                image::Rgba([0, 0, 0, 255])
            } else {
                image::Rgba([0, 0, 0, 0])
            };
        }
    }
}

/// Link from an element to the object it was read from in a native foreign document.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug, Default)]
pub struct NativeRef {
    pub name: String,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Element {
    pub kind: Kind,
    pub content: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub font_mm: f32,
    #[serde(default)]
    pub style: TextStyle,
    #[serde(default)]
    pub barcode_format: BarcodeFormat,
    /// Print the encoded value beneath linear barcodes.
    #[serde(default)]
    pub human_readable: bool,
    #[serde(default)]
    pub qr_ecc: QrEcc,
    #[serde(default)]
    pub qr_version: u8,
    #[serde(default = "default_qr_margin")]
    pub qr_margin: u8,
    #[serde(default = "default_arc_degrees")]
    pub arc_degrees: f32,
    #[serde(default)]
    pub shape: ShapeKind,
    #[serde(default = "default_stroke")]
    pub stroke_mm: f32,
    #[serde(default)]
    pub fill: bool,
    /// Clockwise rotation in degrees, a multiple of 90.
    #[serde(default)]
    pub rotation: u16,
    #[serde(default)]
    pub locked: bool,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default = "yes")]
    pub printable: bool,
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub anchor: Anchor,
    #[serde(default)]
    pub image: Option<EmbeddedImage>,
    /// How an image is turned into printable black and white.
    #[serde(default)]
    pub image_look: ImageLook,
    #[serde(default)]
    pub native: Option<NativeRef>,
    /// Unrecognised fields from an imported WDFX object, written back unchanged.
    #[serde(default)]
    pub wdfx_meta: BTreeMap<String, String>,
}
fn yes() -> bool {
    true
}
fn default_qr_margin() -> u8 {
    4
}
fn default_arc_degrees() -> f32 {
    120.
}
fn default_stroke() -> f32 {
    0.2
}
/// Where a new object lands: in the middle when that is free, else in the free place nearest
/// to it, below what is there rather than above, made smaller if it only fits so. On a full
/// label it goes where it covers least.
pub fn free_place(e: Element, others: &[Element], cell: &GridCell) -> Element {
    // A border or a background fills the label and leaves its inside free.
    let taken: Vec<&Element> = others.iter().filter(|o| o.width * o.height < cell.width * cell.height * 0.7).collect();
    // With a little air between objects.
    const GAP: f32 = 0.8;
    let covered = |x: f32, y: f32, w: f32, h: f32| -> f32 {
        taken.iter().map(|o| ((x + w).min(o.x + o.width + GAP) - x.max(o.x - GAP)).max(0.) * ((y + h).min(o.y + o.height + GAP) - y.max(o.y - GAP)).max(0.)).sum()
    };
    let mut best = (covered(e.x, e.y, e.width, e.height), e.clone());
    let mut full_size = None;
    if best.0 <= 0. {
        return e;
    }
    for scale in [1f32, 0.8, 0.6] {
        let (w, h) = (e.width * scale, e.height * scale);
        let (free_x, free_y) = (cell.width - w - 2., cell.height - h - 2.);
        if free_x < 0. || free_y < 0. {
            continue;
        }
        let steps = |free: f32| (free * 2.).ceil().clamp(1., 60.) as usize;
        let mut nearest = f32::MAX;
        for i in 0..=steps(free_x) {
            for j in 0..=steps(free_y) {
                let x = cell.x + 1. + free_x * i as f32 / steps(free_x) as f32;
                let y = cell.y + 1. + free_y * j as f32 / steps(free_y) as f32;
                let over = covered(x, y, w, h);
                let down = y + h / 2. - cell.y - cell.height / 2.;
                let away = (x + w / 2. - cell.x - cell.width / 2.).hypot(if down < 0. { down * 1.5 } else { down });
                if over < best.0 - 0.01 || (over <= best.0 && away < nearest) {
                    nearest = away;
                    best = (over, Element { x, y, width: w, height: h, font_mm: e.font_mm * scale, ..e.clone() });
                }
            }
        }
        if best.0 <= 0. {
            return best.1;
        }
        full_size.get_or_insert_with(|| best.1.clone());
    }
    full_size.unwrap_or(best.1)
}
/// The object a click at `x`, `y` means: the topmost one there. Inside a border or an empty
/// frame that is the object seen through it, or the innermost frame when there is none.
/// (The phone does the same: `hit` in LabelScreen.kt.)
pub fn hit(elements: &[Element], x: f32, y: f32, slack: f32) -> Option<usize> {
    let within = |e: &Element, grow: f32| x >= e.x - grow && x <= e.x + e.width + grow && y >= e.y - grow && y <= e.y + e.height + grow;
    let area = |i: usize| elements[i].width * elements[i].height;
    let mut frame: Option<usize> = None;
    for (i, e) in elements.iter().enumerate().rev().filter(|(_, e)| e.visible && within(e, slack)) {
        if e.is_outline() && within(e, -(slack + e.stroke_mm)) {
            if frame.is_none_or(|f| area(i) < area(f)) {
                frame = Some(i);
            }
        } else if frame.is_none_or(|f| area(i) < area(f)) {
            return Some(i);
        }
    }
    frame
}
impl Element {
    pub fn new(kind: Kind, content: impl Into<String>, x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            kind,
            content: content.into(),
            x,
            y,
            width: w,
            height: h,
            font_mm: 3.,
            style: TextStyle::default(),
            barcode_format: BarcodeFormat::default(),
            human_readable: false,
            qr_ecc: QrEcc::default(),
            qr_version: 0,
            qr_margin: 4,
            arc_degrees: 120.,
            shape: ShapeKind::default(),
            stroke_mm: default_stroke(),
            fill: false,
            rotation: 0,
            locked: false,
            visible: true,
            printable: true,
            group: None,
            name: String::new(),
            anchor: Anchor::TopLeft,
            image: None,
            image_look: ImageLook::default(),
            native: None,
            wdfx_meta: BTreeMap::new(),
        }
    }
    /// Only its line shows (a border, an empty frame); what lies inside it is seen through it.
    pub fn is_outline(&self) -> bool {
        self.kind == Kind::Rectangle && (!self.fill || matches!(self.shape, ShapeKind::Border(_)))
    }
    /// Embedded bytes for this image element's current content, if any.
    pub fn embedded_image(&self, content: &str) -> Option<&[u8]> {
        self.image
            .as_ref()
            .filter(|image| image.source == content)
            .map(|image| image.bytes.as_slice())
    }
    /// Moves flags written by Label Studio ≤ 0.6 as metadata strings into typed fields.
    fn migrate_legacy(&mut self) {
        let meta = &mut self.wdfx_meta;
        if let Some(group) = meta.remove("labelStudioGroup") {
            self.group = Some(group);
        }
        if let Some(v) = meta.remove("labelStudioLocked") {
            self.locked = v == "true";
        }
        if let Some(v) = meta.remove("labelStudioVisible") {
            self.visible = v != "false";
        }
        if let Some(v) = meta.remove("labelStudioPrintable") {
            self.printable = v != "false";
        }
        if let Some(v) = meta.remove("labelStudioRotation") {
            self.rotation = v.parse::<u16>().unwrap_or(0) % 360;
        }
        if let Some(v) = meta.remove("labelStudioStrokeWidth") {
            self.stroke_mm = v.parse().unwrap_or(self.stroke_mm);
        }
        let bytes = meta.remove("labelStudioImageBytes");
        let source = meta.remove("labelStudioImageContent");
        if let (Some(bytes), Some(source)) = (bytes, source) {
            use base64::Engine;
            if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(bytes) {
                self.image = Some(EmbeddedImage { source, bytes });
            }
        }
        if self.style.family.is_empty() {
            if let Some(family) = meta.get("fontName") {
                self.style.family = family.clone();
            }
            if meta.get("fontStyle").is_some_and(|s| s == "0x1") {
                self.style.bold = true;
            }
        }
        // Artefacts of the removed BarTender automation bridge.
        meta.retain(|key, _| !key.starts_with("bt"));
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Project {
    pub version: u32,
    #[serde(default = "default_label_name")]
    pub name: String,
    #[serde(default)]
    pub tag: String,
    pub width: f32,
    pub height: f32,
    #[serde(default)]
    pub offset_x: f32,
    #[serde(default)]
    pub offset_y: f32,
    #[serde(default)]
    pub grid: LabelGrid,
    #[serde(default = "default_print_darkness")]
    pub print_darkness: u8,
    /// Print speed in inches per second; 0 leaves the printer setting unchanged.
    #[serde(default)]
    pub print_speed: u8,
    /// Gap between labels on the roll, used by native printer languages.
    #[serde(default = "default_gap")]
    pub gap_mm: f32,
    /// Print this label upside down (stock loaded the other way round). Combined with the
    /// printer's own setting: two flips cancel out.
    #[serde(default)]
    pub print_flip: bool,
    /// How the label turns on the printer: -1 automatic, else 0, 90, 180 or 270 degrees.
    #[serde(default = "default_rotate")]
    pub print_rotate: i16,
    /// Corner radius of die-cut stock, shown in the editor only.
    #[serde(default)]
    pub corner_radius_mm: f32,
    pub elements: Vec<Element>,
    /// Labels in a numbered series (counters advance on each); 0 is no series.
    /// Ignored when data is attached: then every record is a label.
    #[serde(default)]
    pub series: u32,
    /// Data column holding how many copies of each record to print (blank or 0 skips it).
    #[serde(default)]
    pub copies_column: Option<String>,
    /// With labels across: the editor shows one label at a time (each can differ)
    /// rather than the whole row.
    #[serde(default)]
    pub edit_each: bool,
    #[serde(default)]
    /// Shared so undo snapshots do not copy large tables.
    pub data: Option<std::sync::Arc<crate::data::DataSource>>,
    /// Unrecognised template fields from an imported WDFX file.
    #[serde(default)]
    pub wdfx_meta: BTreeMap<String, String>,
}
fn default_rotate() -> i16 {
    -1
}

fn default_gap() -> f32 {
    3.
}
impl Default for Project {
    fn default() -> Self {
        Self {
            version: 1,
            name: default_label_name(),
            tag: String::new(),
            width: 50.,
            height: 15.,
            offset_x: 0.,
            offset_y: 0.,
            grid: LabelGrid::default(),
            print_darkness: default_print_darkness(),
            print_speed: 0,
            gap_mm: default_gap(),
            print_flip: false,
            print_rotate: -1,
            corner_radius_mm: 0.,
            elements: vec![Element::new(Kind::Text, "YOUR LABEL", 2., 2., 46., 10.)],
            series: 0,
            copies_column: None,
            edit_each: false,
            data: None,
            wdfx_meta: BTreeMap::new(),
        }
    }
}
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
pub struct LabelGrid {
    pub columns: u8,
    pub rows: u8,
    pub gap_x: f32,
    pub gap_y: f32,
    pub show_guides: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridCell {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
impl Default for LabelGrid {
    fn default() -> Self {
        Self {
            columns: 1,
            rows: 1,
            gap_x: 0.,
            gap_y: 0.,
            show_guides: true,
        }
    }
}
impl LabelGrid {
    pub fn count(self) -> usize {
        usize::from(self.columns) * usize::from(self.rows)
    }
    pub fn cell(self, page_width: f32, page_height: f32, index: usize) -> GridCell {
        let cols = usize::from(self.columns.max(1));
        let rows = usize::from(self.rows.max(1));
        let width = (page_width - (cols - 1) as f32 * self.gap_x) / cols as f32;
        let height = (page_height - (rows - 1) as f32 * self.gap_y) / rows as f32;
        let column = index % cols;
        let row = (index / cols).min(rows - 1);
        GridCell {
            x: column as f32 * (width + self.gap_x),
            y: row as f32 * (height + self.gap_y),
            width,
            height,
        }
    }
    pub fn cell_at(self, page_width: f32, page_height: f32, x: f32, y: f32) -> usize {
        (0..self.count())
            .min_by(|&a, &b| {
                let distance = |index| {
                    let cell = self.cell(page_width, page_height, index);
                    let cx = cell.x + cell.width / 2.;
                    let cy = cell.y + cell.height / 2.;
                    (cx - x).powi(2) + (cy - y).powi(2)
                };
                distance(a).total_cmp(&distance(b))
            })
            .unwrap_or(0)
    }
}
fn default_label_name() -> String {
    "Untitled label".into()
}
fn default_print_darkness() -> u8 {
    7
}
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
pub struct Calibration {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
}
impl Default for Calibration {
    fn default() -> Self {
        Self {
            x: 0.,
            y: 0.,
            scale: 100.,
        }
    }
}
pub const MAX_ELEMENTS: usize = 500;
/// Most labels in one numbered series.
pub const MAX_SERIES: u32 = 5000;
/// A quantity as a sheet shows it: "12", "1,200", "1 200", "3.00", "5 pcs"; blank or a dash is
/// 0. None for anything that is not a whole number, so nobody has to guess what was meant.
pub fn quantity(cell: &str) -> Option<u32> {
    let chars: Vec<char> = cell.trim().chars().collect();
    let gap = |c: &char| c.is_whitespace() || *c == '\'';
    let is_digit = |c: &&char| c.is_ascii_digit();
    // A gap between digits groups thousands ("1 200"); "1 2" is two numbers.
    for (i, _) in chars.iter().enumerate().filter(|(i, c)| gap(c) && !chars[..*i].last().is_some_and(gap)) {
        let wide = chars[i..].iter().take_while(|c| gap(c)).count();
        let before = chars[..i].iter().rev().take_while(is_digit).count();
        let after = chars[i + wide..].iter().take_while(is_digit).count();
        if before > 0 && after > 0 && (wide > 1 || before > 3 || after != 3) {
            return None;
        }
    }
    let text: String = chars.iter().filter(|c| !gap(c)).collect();
    // A unit after the number: "5 pcs", "7 Stk.". Any other letters may mean something
    // ("10k", "2 dozen"), so they are not guessed at.
    const UNITS: [&str; 16] = ["pcs", "pc", "pieces", "piece", "units", "unit", "labels", "label", "stk", "stück", "st", "szt", "nos", "no", "ea", "ks"];
    let digits_end = text.trim_end_matches(|c: char| c.is_alphabetic() || c == '.');
    let unit = text[digits_end.len()..].trim_matches('.').to_lowercase();
    let text = if unit.is_empty() || UNITS.contains(&unit.as_str()) { digits_end } else { text.as_str() };
    if text.is_empty() {
        return cell.trim().is_empty().then_some(0);
    }
    if matches!(text, "-" | "–" | "—") {
        return Some(0);
    }
    let mut groups = text.split(',');
    let first = groups.next().unwrap_or_default();
    let rest: Vec<&str> = groups.collect();
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let plain = match rest.as_slice() {
        [] => text.to_string(),
        // "2,00": a decimal comma with nothing after it.
        [zeros] if digits(zeros) && zeros.len() < 3 => format!("{first}.{zeros}"),
        // "1,200" and "1,200,000.00": thousands.
        _ => {
            let (last, middle) = rest.split_last()?;
            let (last, decimals) = last.split_once('.').unwrap_or((last, "0"));
            // "0,125" is a fraction: no thousand starts with a zero.
            let grouped = (1..=3).contains(&first.len()) && !first.starts_with('0') && middle.iter().chain([&last]).all(|g| g.len() == 3 && digits(g));
            if !grouped {
                return None;
            }
            format!("{first}{}{last}.{decimals}", middle.concat())
        }
    };
    let (whole, decimals) = plain.split_once('.').unwrap_or((&plain, "0"));
    if !digits(whole) || !digits(decimals) || decimals.bytes().any(|b| b != b'0') {
        return None;
    }
    // "3.000" is three in one country and three thousand in the next: ask, never guess.
    if rest.is_empty() && decimals.len() == 3 {
        return None;
    }
    whole.parse().ok().filter(|n| *n <= 1_000_000)
}

impl Project {
    /// How many different labels this prints: one per data record, else the length of
    /// its numbered series.
    /// A name to offer when the label is saved for the first time, while it still has the one
    /// every new label gets: its first words, or its size. None when it was named.
    pub fn name_idea(&self) -> Option<String> {
        if !matches!(self.name.trim(), "" | "Untitled label" | "New label" | "Serial labels") {
            return None;
        }
        let words = self
            .elements
            .iter()
            .filter(|e| e.visible && matches!(e.kind, Kind::Text | Kind::ArcText) && !e.content.contains("{{"))
            .filter_map(|e| e.content.lines().map(str::trim).find(|l| l.chars().any(char::is_alphabetic)))
            .find(|l| !matches!(*l, "Text" | "CURVED TEXT"))
            .map(|l| l.chars().take(40).collect::<String>().trim().to_string());
        Some(words.unwrap_or_else(|| {
            let mm = |v: f32| format!("{:.1}", v).trim_end_matches('0').trim_end_matches('.').to_string();
            format!("{} {} × {} mm", if self.has_counters() { "Serial labels" } else { "Label" }, mm(self.width), mm(self.height))
        }))
    }

    pub fn records(&self) -> usize {
        match &self.data {
            Some(d) => d.count().max(1),
            None => self.series.clamp(1, MAX_SERIES) as usize,
        }
    }

    /// Whether labels differ from one another without data (counters).
    pub fn has_counters(&self) -> bool {
        self.elements.iter().any(|e| ["{{#}}", "{{serial:", "{{count:"].iter().any(|c| e.content.contains(c)))
    }

    /// Where a numbered series ends: places after it stay empty. None when every place of a
    /// row is filled. A series of one counts only with a number on the label.
    pub fn series_end(&self) -> Option<usize> {
        let ends = self.data.is_none() && (self.series > 1 || self.series == 1 && self.has_counters());
        ends.then(|| self.records())
    }

    /// Copies to print of record `row`, from the copies column (1 without one). The cell's
    /// text when it is not a whole number: such a row must never be skipped in silence.
    pub fn copies_of(&self, row: usize) -> Result<u32, &str> {
        let (Some(data), Some(column)) = (&self.data, &self.copies_column) else {
            return Ok(1);
        };
        // Exactly this column; its name in other capitals only when there is none.
        let find = |same: fn(&str, &str) -> bool| data.headers.iter().position(|h| same(h, column));
        let Some(i) = find(|a, b| a == b).or_else(|| find(|a, b| a.eq_ignore_ascii_case(b))) else {
            return Ok(1);
        };
        // What the sheet hides behind a rounded number is not a quantity.
        if let Some(number) = data.number_behind(row, i) {
            return Err(number);
        }
        let cell = data.rows.get(row).and_then(|r| r.get(i)).map_or("", String::as_str);
        quantity(cell).ok_or(cell)
    }

    /// Upgrades documents written by earlier versions. Call after deserializing.
    pub fn normalize(&mut self) {
        for e in &mut self.elements {
            e.migrate_legacy();
        }
        self.wdfx_meta.retain(|key, _| !key.starts_with("bt"));
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err("Unsupported project version".into());
        }
        if !self.width.is_finite()
            || !self.height.is_finite()
            || !self.offset_x.is_finite()
            || !self.offset_y.is_finite()
            || !(1.0..=1000.).contains(&self.width)
            || !(1.0..=1000.).contains(&self.height)
        {
            return Err("Paper dimensions must be between 1 and 1000 mm".into());
        }
        let grid = self.grid;
        if !(1..=15).contains(&self.print_darkness) {
            return Err("Print darkness must be between 1 and 15".into());
        }
        if !self.gap_mm.is_finite() || !(0.0..=50.).contains(&self.gap_mm) {
            return Err("Label gap must be between 0 and 50 mm".into());
        }
        if !(1..=10).contains(&grid.columns)
            || !(1..=10).contains(&grid.rows)
            || !grid.gap_x.is_finite()
            || !grid.gap_y.is_finite()
            || grid.gap_x < 0.
            || grid.gap_y < 0.
            || grid.cell(self.width, self.height, 0).width < 1.
            || grid.cell(self.width, self.height, 0).height < 1.
        {
            return Err("Grid sections must be at least 1 mm with nonnegative gaps".into());
        }
        if self.elements.len() > MAX_ELEMENTS {
            return Err(format!("A label can hold up to {MAX_ELEMENTS} objects"));
        }
        if let Some(data) = &self.data {
            data.validate()?;
        }
        for e in &self.elements {
            if !(0.2..=5.).contains(&e.style.width_scale) {
                return Err("Font width scale must be between 20% and 500%".into());
            }
            if [
                e.x,
                e.y,
                e.width,
                e.height,
                e.font_mm,
                e.arc_degrees,
                e.stroke_mm,
            ]
            .iter()
            .any(|v| !v.is_finite())
                || e.width <= 0.
                || e.height <= 0.
                || e.font_mm <= 0.
                || e.stroke_mm < 0.
                || !(20.0..=300.).contains(&e.arc_degrees)
            {
                return Err("Object geometry must be finite and sizes must be positive".into());
            }
            if e.content.len() > 10000 {
                return Err("Object content is too long".into());
            }
        }
        Ok(())
    }
}
pub fn mm_pixels(mm: f32, dpi: f32) -> i32 {
    (mm * dpi / 25.4).round() as i32
}

mod base64_bytes {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(bytes: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&STANDARD.encode(bytes))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(d)?;
        STANDARD.decode(text).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_inside_a_border_means_what_is_inside() {
        let text = Element::new(Kind::Text, "Price", 10., 10., 20., 5.);
        let mut border = Element::new(Kind::Rectangle, "", 1., 1., 48., 28.);
        border.shape = ShapeKind::Border(crate::borders::BorderStyle::SolidThin);
        let photo = Element::new(Kind::Image, "", 0., 0., 50., 30.);
        // The border on top, as when it is added last.
        let all = [text.clone(), border.clone()];
        assert_eq!(hit(&all, 15., 12., 0.3), Some(0), "the text inside");
        assert_eq!(hit(&all, 1.1, 15., 0.3), Some(1), "the border on its line");
        assert_eq!(hit(&all, 40., 25., 0.3), Some(1), "and where nothing else is");
        assert_eq!(hit(&all, 60., 25., 0.3), None);
        // A small empty frame on a picture is still the frame, and the innermost of two.
        let small = Element::new(Kind::Rectangle, "", 8., 8., 24., 9.);
        assert_eq!(hit(&[photo.clone(), small.clone()], 12., 9.5, 0.3), Some(1));
        assert_eq!(hit(&[text.clone(), small.clone(), border.clone()], 9.5, 16., 0.3), Some(1));
        assert_eq!(hit(&[text.clone(), small, border.clone()], 15., 12., 0.3), Some(0));
        // A filled shape hides what is under it.
        let mut filled = Element::new(Kind::Rectangle, "", 5., 5., 40., 20.);
        filled.fill = true;
        assert_eq!(hit(&[text.clone(), filled], 15., 12., 0.3), Some(1));
        // What is hidden cannot be clicked.
        border.visible = false;
        assert_eq!(hit(&[text, border], 40., 25., 0.3), None);
    }
    #[test]
    fn inch_preset_is_exact() {
        assert_eq!(mm_pixels(101.6, 300.), 1200);
        assert_eq!(mm_pixels(152.4, 300.), 1800);
    }
    #[test]
    fn invalid_geometry_is_rejected() {
        let mut p = Project::default();
        p.width = f32::NAN;
        assert!(p.validate().is_err());
        p.width = 50.;
        p.elements[0].width = 0.;
        assert!(p.validate().is_err());
    }
    #[test]
    fn project_roundtrip() {
        let p = Project::default();
        let q: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(q.width, 50.);
        assert_eq!(q.elements[0].content, "YOUR LABEL");
        assert!(q.elements[0].visible && q.elements[0].printable);
    }
    #[test]
    fn legacy_metadata_flags_migrate_to_fields() {
        let json = r#"{"version":1,"width":50,"height":15,"elements":[{"kind":"Text","content":"A",
            "x":1,"y":1,"width":5,"height":5,"font_mm":3,"wdfx_meta":{"labelStudioGroup":"g1",
            "labelStudioLocked":"true","labelStudioPrintable":"false","labelStudioRotation":"90",
            "btXml":"<x/>","fontName":"Arial","fontStyle":"0x1"}}]}"#;
        let mut p: Project = serde_json::from_str(json).unwrap();
        p.normalize();
        let e = &p.elements[0];
        assert_eq!(e.group.as_deref(), Some("g1"));
        assert!(e.locked && !e.printable && e.visible);
        assert_eq!(e.rotation, 90);
        assert_eq!(e.style.family, "Arial");
        assert!(e.style.bold);
        assert!(!e
            .wdfx_meta
            .keys()
            .any(|k| k.starts_with("labelStudio") || k.starts_with("bt")));
    }
    #[test]
    fn anchor_fractions() {
        assert_eq!(Anchor::from_index(3).fractions(), (0., 0.5));
        assert_eq!(Anchor::from_index(8).fractions(), (1., 1.));
    }
    #[test]
    fn multi_up_cells_use_section_geometry() {
        let grid = LabelGrid {
            columns: 3,
            rows: 1,
            gap_x: 2.,
            gap_y: 0.,
            show_guides: true,
        };
        let first = grid.cell(50., 15., 0);
        let third = grid.cell(50., 15., 2);
        assert!((first.width - 46. / 3.).abs() < 0.001);
        assert!((third.x + third.width - 50.).abs() < 0.001);
        assert_eq!(grid.cell_at(50., 15., 45., 7.), 2);
        let mut project = Project::default();
        project.grid = grid;
        assert!(project.validate().is_ok());
        project.grid.gap_x = 30.;
        assert!(project.validate().is_err());
    }
}

#[cfg(test)]
mod image_look_tests {
    use super::*;

    fn gradient() -> image::RgbaImage {
        image::RgbaImage::from_fn(64, 16, |x, _| {
            let v = (x * 4) as u8;
            image::Rgba([v, v, v, 255])
        })
    }

    #[test]
    fn threshold_and_dither_make_pure_black_dots() {
        for mode in [ImageMode::Threshold, ImageMode::Dither, ImageMode::Dots] {
            let mut img = gradient();
            ImageLook {
                mode,
                ..Default::default()
            }
            .apply(&mut img);
            assert!(img
                .pixels()
                .all(|p| *p == image::Rgba([0, 0, 0, 255]) || p[3] == 0));
            // Dark side mostly black, light side mostly empty.
            let dark = (0..8).filter(|x| img.get_pixel(*x, 8)[3] == 255).count();
            let light = (56..64).filter(|x| img.get_pixel(*x, 8)[3] == 255).count();
            assert!(dark > light, "{mode:?}");
        }
        // Dithering keeps mid-tones as a mix; a threshold does not.
        let mut d = gradient();
        ImageLook {
            mode: ImageMode::Dither,
            ..Default::default()
        }
        .apply(&mut d);
        let mid: usize = (24..40)
            .map(|x| (0..16).filter(|y| d.get_pixel(x, *y)[3] == 255).count())
            .sum();
        assert!(mid > 40 && mid < 216, "{mid}");
    }

    #[test]
    fn invert_level_and_original() {
        let mut img = gradient();
        ImageLook {
            mode: ImageMode::Threshold,
            invert: true,
            ..Default::default()
        }
        .apply(&mut img);
        assert_eq!(
            img.get_pixel(63, 0)[3],
            255,
            "inverted: light becomes black"
        );
        let mut orig = gradient();
        ImageLook::default().apply(&mut orig);
        assert_eq!(orig, gradient());
        assert_eq!(
            ImageLook::suggest(&image::DynamicImage::ImageRgba8(gradient())).mode,
            ImageMode::Dither
        );
        let logo = image::RgbaImage::from_fn(32, 32, |x, _| {
            if x < 16 {
                image::Rgba([0, 0, 0, 255])
            } else {
                image::Rgba([255; 4])
            }
        });
        assert_eq!(
            ImageLook::suggest(&image::DynamicImage::ImageRgba8(logo)).mode,
            ImageMode::Threshold
        );
    }
}
