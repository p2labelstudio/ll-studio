//! Ready-made label templates that ship with both apps, grouped by trade.
//!
//! Each template is drawn by a layout function from the label's size, so one layout
//! serves every stock size it suits and new sizes are one line. [`entries`] lists them;
//! [`build`] makes the label to open in the editor. The sample text is placeholder
//! content for the user to replace.
use crate::model::{Align, BarcodeFormat, Element, Kind, Project, ShapeKind, VAlign};

pub struct Category {
    pub id: &'static str,
    pub name: &'static str,
    /// Icon name in the apps' shared icon set.
    pub icon: &'static str,
}

pub const CATEGORIES: &[Category] = &[
    Category {
        id: "popular",
        name: "Popular",
        icon: "star",
    },
    Category {
        id: "general",
        name: "General",
        icon: "tag",
    },
    Category {
        id: "shipping",
        name: "Shipping",
        icon: "truck",
    },
    Category {
        id: "retail",
        name: "Retail & price",
        icon: "store",
    },
    Category {
        id: "food",
        name: "Food",
        icon: "utensils",
    },
    Category {
        id: "jewellery",
        name: "Jewellery",
        icon: "gem",
    },
    Category {
        id: "clothing",
        name: "Clothing",
        icon: "shirt",
    },
    Category {
        id: "cable",
        name: "Cable & network",
        icon: "cable",
    },
    Category {
        id: "storage",
        name: "Home & storage",
        icon: "box",
    },
    Category {
        id: "office",
        name: "Office & files",
        icon: "folder",
    },
    Category {
        id: "asset",
        name: "Asset tags",
        icon: "shield",
    },
    Category {
        id: "warehouse",
        name: "Warehouse",
        icon: "warehouse",
    },
    Category {
        id: "electrical",
        name: "Electrical & safety",
        icon: "zap",
    },
    Category {
        id: "lab",
        name: "Laboratory & medical",
        icon: "flask",
    },
    Category {
        id: "school",
        name: "School",
        icon: "school",
    },
    Category {
        id: "round",
        name: "Round",
        icon: "circle",
    },
];

#[derive(Clone, Debug)]
pub struct Entry {
    /// Stable id, e.g. `retail-price-50x30`.
    pub id: String,
    pub name: String,
    pub category: &'static str,
    pub width: f32,
    pub height: f32,
    /// Shown as well under "Popular".
    pub popular: bool,
    /// Die-cut circle.
    pub round: bool,
    layout: Layout,
}

type Layout = fn(&mut Sheet);

/// A label being laid out: its size, a safe margin, and helpers that place objects.
pub struct Sheet {
    p: Project,
    /// Label width and height.
    w: f32,
    h: f32,
    /// Margin kept clear at the edges.
    m: f32,
}

/// Rough count of letters a line prints, with `{{…}}` fields counted as what they
/// usually expand to.
fn letters(s: &str) -> f32 {
    let mut n = 0.;
    let mut rest = s;
    while let Some(start) = rest.find("{{") {
        n += rest[..start].chars().count() as f32;
        let inside = &rest[start + 2..];
        let field = &inside[..inside.find("}}").unwrap_or(inside.len())];
        let end = (start + 2 + field.len() + 2).min(rest.len());
        n += match field.split_once(':') {
            Some((name, format)) if name.starts_with("serial") => {
                format.split('/').next().unwrap_or("").len() as f32
            }
            Some((_, format)) => format.len() as f32 * 0.9 + 1.,
            None => 10.,
        };
        rest = &rest[end..];
    }
    (n + rest.chars().count() as f32).max(1.)
}

impl Sheet {
    fn new(name: &str, w: f32, h: f32) -> Self {
        let p = Project {
            name: name.to_string(),
            width: w,
            height: h,
            elements: Vec::new(),
            ..Default::default()
        };
        Self {
            p,
            w,
            h,
            m: (w.min(h) * 0.06).clamp(0.8, 4.),
        }
    }
    /// Width and height inside the margins.
    fn iw(&self) -> f32 {
        self.w - 2. * self.m
    }
    fn ih(&self) -> f32 {
        self.h - 2. * self.m
    }
    fn push(&mut self, e: Element) -> &mut Element {
        self.p.elements.push(e);
        self.p.elements.last_mut().unwrap()
    }
    /// One line of text filling the height of its box, smaller when the box is too
    /// narrow for the words at that height.
    fn text(&mut self, s: &str, x: f32, y: f32, w: f32, h: f32) -> &mut Element {
        let mut e = Element::new(Kind::Text, s, x, y, w.max(1.), h.max(0.8));
        e.font_mm = (h * 0.8).min(w / (letters(s) * 0.56)).clamp(1.2, 40.);
        e.style.valign = VAlign::Middle;
        self.push(e)
    }
    fn bold(&mut self, s: &str, x: f32, y: f32, w: f32, h: f32) -> &mut Element {
        let e = self.text(s, x, y, w * 0.93, h);
        e.width = w.max(1.);
        e.style.bold = true;
        e
    }
    fn centre(&mut self, s: &str, x: f32, y: f32, w: f32, h: f32) -> &mut Element {
        let e = self.text(s, x, y, w, h);
        e.style.align = Align::Center;
        e
    }
    fn heading(&mut self, s: &str, x: f32, y: f32, w: f32, h: f32) -> &mut Element {
        let e = self.bold(s, x, y, w, h);
        e.style.align = Align::Center;
        e
    }
    /// White letters on a black band.
    fn band(&mut self, s: &str, x: f32, y: f32, w: f32, h: f32) -> &mut Element {
        let e = self.heading(s, x, y, w * 0.86, h * 0.78);
        e.width = w.max(1.);
        e.height = h.max(0.8);
        e.style.inverse = true;
        e
    }
    /// Several lines at a set letter height, wrapped to the box.
    fn para(&mut self, s: &str, x: f32, y: f32, w: f32, h: f32, font: f32) -> &mut Element {
        let mut e = Element::new(Kind::Text, s, x, y, w.max(1.), h.max(0.8));
        // The largest size up to `font` at which the wrapped lines fit the box.
        let mut size = font.clamp(1.2, 30.);
        while size > 1.2 {
            // Wide enough for the letters of any system: Linux has wider ones than Windows.
            let per_line = (w / (size * 0.56)).floor().max(1.);
            let lines: f32 = s
                .lines()
                .map(|l| (letters(l) / per_line).ceil().max(1.))
                .sum();
            if lines * size * 1.36 <= h {
                break;
            }
            size -= 0.1;
        }
        e.font_mm = size;
        e.style.wrap = true;
        self.push(e)
    }
    fn date(&mut self, format: &str, x: f32, y: f32, w: f32, h: f32) -> &mut Element {
        let mut e = Element::new(Kind::Time, format, x, y, w.max(1.), h.max(0.8));
        e.font_mm = (h * 0.8).clamp(1.2, 30.);
        e.style.valign = VAlign::Middle;
        self.push(e)
    }
    fn barcode(
        &mut self,
        format: BarcodeFormat,
        s: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    ) -> &mut Element {
        let mut e = Element::new(Kind::Barcode, s, x, y, w.max(4.), h.max(3.));
        e.barcode_format = format;
        e.human_readable = h >= 7.;
        e.font_mm = (h * 0.16).min(w / (letters(s) * 0.62)).clamp(1.3, 3.2);
        e.style.align = Align::Center;
        self.push(e)
    }
    fn code128(&mut self, s: &str, x: f32, y: f32, w: f32, h: f32) -> &mut Element {
        self.barcode(BarcodeFormat::Code128, s, x, y, w, h)
    }
    fn qr(&mut self, s: &str, x: f32, y: f32, side: f32) -> &mut Element {
        let mut e = Element::new(Kind::Qr, s, x, y, side.max(5.), side.max(5.));
        // The clear space the standard asks for belongs to the code.
        e.qr_margin = 4;
        self.push(e)
    }
    fn hline(&mut self, x: f32, y: f32, w: f32) -> &mut Element {
        let stroke = (self.w.min(self.h) * 0.012).clamp(0.2, 0.6);
        let mut e = Element::new(Kind::Line, "", x, y - 0.3, w.max(1.), 0.6);
        e.stroke_mm = stroke;
        self.push(e)
    }
    fn vline(&mut self, x: f32, y: f32, h: f32) -> &mut Element {
        let stroke = (self.w.min(self.h) * 0.012).clamp(0.2, 0.6);
        let mut e = Element::new(Kind::Line, "", x - 0.3, y, 0.6, h.max(1.));
        e.stroke_mm = stroke;
        self.push(e)
    }
    fn shape(
        &mut self,
        shape: ShapeKind,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        fill: bool,
    ) -> &mut Element {
        let stroke = (self.w.min(self.h) * 0.015).clamp(0.25, 0.8);
        let mut e = Element::new(Kind::Rectangle, "", x, y, w.max(0.6), h.max(0.6));
        e.shape = shape;
        e.fill = fill;
        e.stroke_mm = stroke;
        self.push(e)
    }
    /// An outline just inside the label edge.
    fn frame(&mut self) {
        let k = self.m * 0.45;
        let (w, h) = (self.w, self.h);
        self.shape(ShapeKind::Rectangle, k, k, w - 2. * k, h - 2. * k, false);
    }
    fn table(&mut self, rows: &str, x: f32, y: f32, w: f32, h: f32) -> &mut Element {
        let count = rows.lines().count().max(1) as f32;
        let mut e = Element::new(Kind::Table, rows, x, y, w.max(4.), h.max(3.));
        e.font_mm = (h / count * 0.55).clamp(1.3, 6.);
        e.stroke_mm = 0.25;
        self.push(e)
    }
}

// ---------------------------------------------------------------------------
// Layouts. Each fills a `Sheet` from its size alone.
// ---------------------------------------------------------------------------

/// A blank label with one line of text to start from.
fn simple(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.heading("Your text", m, m + ih * 0.25, iw, ih * 0.5);
}

fn two_lines(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.heading("TITLE", m, m, iw, ih * 0.52);
    s.centre("Second line", m, m + ih * 0.6, iw, ih * 0.36);
}

fn text_barcode(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.heading("Product name", m, m, iw, ih * 0.26);
    s.code128(
        "12345678",
        m + iw * 0.08,
        m + ih * 0.32,
        iw * 0.84,
        ih * 0.68,
    );
}

fn text_qr(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    let side = ih.min(iw * 0.45);
    s.qr("https://example.com", m, m + (ih - side) / 2., side);
    let x = m + side + m;
    s.bold("Scan me", x, m + ih * 0.12, iw - side - m, ih * 0.34);
    s.para(
        "Link, Wi-Fi, contact or any text",
        x,
        m + ih * 0.52,
        iw - side - m,
        ih * 0.44,
        (ih * 0.14).max(1.6),
    );
}

fn framed_title(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.frame();
    s.heading("NOTICE", m * 1.6, m + ih * 0.08, iw - m * 1.2, ih * 0.36);
    s.hline(m * 2., m + ih * 0.5, iw - m * 2.);
    s.centre(
        "Write the details here",
        m * 1.6,
        m + ih * 0.58,
        iw - m * 1.2,
        ih * 0.3,
    );
}

fn address(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.bold("To", m, m, iw, ih * 0.14);
    s.bold("Recipient name", m, m + ih * 0.16, iw, ih * 0.2);
    s.para(
        "House / flat, street\nArea, city – PIN code\nState",
        m,
        m + ih * 0.4,
        iw,
        ih * 0.42,
        ih * 0.11,
    );
    s.text("Phone: 00000 00000", m, m + ih * 0.84, iw, ih * 0.14);
}

fn return_address(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.band("FROM", m, m, iw * 0.3, ih * 0.22);
    s.bold("Your shop name", m, m + ih * 0.28, iw, ih * 0.22);
    s.para(
        "Address line, city – PIN code\nPhone: 00000 00000",
        m,
        m + ih * 0.54,
        iw,
        ih * 0.44,
        ih * 0.13,
    );
}

/// Courier label: from / to blocks, order barcode, weight and routing strip.
fn parcel(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.frame();
    let (x, w) = (m * 1.4, iw - m * 0.8);
    s.band("SHIP TO", x, m * 1.4, w * 0.34, ih * 0.05);
    s.bold("Recipient name", x, m + ih * 0.085, w, ih * 0.065);
    s.para(
        "House / flat, street, landmark\nCity, State – 000000\nPhone: 00000 00000",
        x,
        m + ih * 0.16,
        w,
        ih * 0.17,
        ih * 0.04,
    );
    s.hline(m, m + ih * 0.345, iw);
    s.text("FROM", x, m + ih * 0.36, w * 0.3, ih * 0.035)
        .style
        .bold = true;
    s.para(
        "Your shop name, address, city – 000000",
        x,
        m + ih * 0.4,
        w,
        ih * 0.09,
        ih * 0.034,
    );
    s.hline(m, m + ih * 0.5, iw);
    s.text("Order", x, m + ih * 0.515, w * 0.5, ih * 0.035);
    s.bold("OD-000123", x, m + ih * 0.55, w * 0.55, ih * 0.06);
    s.text("Weight", x + w * 0.62, m + ih * 0.515, w * 0.38, ih * 0.035);
    s.bold("0.50 kg", x + w * 0.62, m + ih * 0.55, w * 0.38, ih * 0.06);
    s.hline(m, m + ih * 0.63, iw);
    s.code128(
        "OD000123456",
        x + w * 0.06,
        m + ih * 0.66,
        w * 0.88,
        ih * 0.2,
    );
    s.band("PREPAID", x, m + ih * 0.9, w * 0.4, ih * 0.075);
    s.heading("STANDARD", x + w * 0.45, m + ih * 0.9, w * 0.55, ih * 0.075);
}

/// Wide courier label for landscape stock.
fn parcel_wide(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.frame();
    let x = m * 1.4;
    let left = iw * 0.53;
    s.band("SHIP TO", x, m * 1.4, left * 0.4, ih * 0.11);
    s.bold("Recipient name", x, m + ih * 0.18, left, ih * 0.13);
    s.para(
        "House / flat, street\nCity, State – 000000\nPhone: 00000 00000",
        x,
        m + ih * 0.34,
        left,
        ih * 0.36,
        ih * 0.085,
    );
    s.text(
        "From: Your shop name, city",
        x,
        m + ih * 0.78,
        left,
        ih * 0.09,
    );
    s.vline(m + iw * 0.57, m, ih);
    let rx = m + iw * 0.6;
    let rw = iw * 0.38;
    s.text("Order", rx, m + ih * 0.04, rw, ih * 0.08);
    s.bold("OD-000123", rx, m + ih * 0.13, rw, ih * 0.13);
    s.code128("OD000123", rx + iw * 0.01, m + ih * 0.32, rw, ih * 0.4);
    s.band("PREPAID", rx, m + ih * 0.78, rw, ih * 0.16);
}

fn fragile(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.band("FRAGILE", m, m, iw, ih * 0.5);
    s.heading("HANDLE WITH CARE", m, m + ih * 0.58, iw, ih * 0.22);
    s.centre("Do not drop  ·  Keep dry", m, m + ih * 0.82, iw, ih * 0.16);
}

fn this_side_up(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.frame();
    let side = (ih * 0.5).min(iw * 0.3);
    for (i, cx) in [0.3, 0.7].into_iter().enumerate() {
        let _ = i;
        let e = s.shape(
            ShapeKind::Arrow,
            m + iw * cx - side / 2.,
            m + ih * 0.1,
            side,
            side,
            true,
        );
        e.rotation = 270;
    }
    s.heading("THIS SIDE UP", m * 1.5, m + ih * 0.68, iw - m, ih * 0.26);
}

fn packing_slip(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.heading("PACKING LIST", m, m, iw, ih * 0.1);
    s.text("Order: OD-000123", m, m + ih * 0.12, iw * 0.55, ih * 0.06);
    s.date("%d-%m-%Y", m + iw * 0.6, m + ih * 0.12, iw * 0.4, ih * 0.06)
        .style
        .align = Align::Right;
    s.table(
        "Item\tQty\nItem one\t1\nItem two\t2\nItem three\t1\n\t\n\t",
        m,
        m + ih * 0.22,
        iw,
        ih * 0.56,
    );
    s.text("Packed by: ________", m, m + ih * 0.82, iw * 0.6, ih * 0.07);
    s.bold("Boxes: 1 of 1", m, m + ih * 0.91, iw, ih * 0.08);
}

fn box_count(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.frame();
    s.centre("BOX", m, m + ih * 0.06, iw, ih * 0.2);
    s.heading(
        "{{serial:1}} of 10",
        m * 1.5,
        m + ih * 0.3,
        iw - m,
        ih * 0.4,
    );
    s.centre("Order OD-000123", m, m + ih * 0.76, iw, ih * 0.18);
}

/// Shelf price: name, big price, barcode.
fn price(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.bold("Product name", m, m, iw, ih * 0.22);
    // Beside the words the bars would be too fine for a scanner on a narrow label.
    if iw < 52. {
        s.bold("MRP ₹ 199.00", m, m + ih * 0.25, iw * 0.62, ih * 0.2);
        s.text("Pack: 1 N", m + iw * 0.66, m + ih * 0.27, iw * 0.34, ih * 0.16);
        s.barcode(BarcodeFormat::Ean13, "8901234567890", m + iw * 0.1, m + ih * 0.5, iw * 0.8, ih * 0.5);
        return;
    }
    s.text(
        "MRP (incl. of all taxes)",
        m,
        m + ih * 0.25,
        iw * 0.55,
        ih * 0.13,
    );
    s.bold("₹ 199.00", m, m + ih * 0.38, iw * 0.55, ih * 0.3);
    s.text("Pack: 1 N", m, m + ih * 0.74, iw * 0.55, ih * 0.14);
    s.barcode(
        BarcodeFormat::Ean13,
        "8901234567890",
        m + iw * 0.58,
        m + ih * 0.3,
        iw * 0.42,
        ih * 0.7,
    );
}

fn price_small(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.centre("Product name", m, m, iw, ih * 0.3);
    s.heading("₹ 99", m, m + ih * 0.32, iw, ih * 0.44);
    s.centre("MRP incl. taxes", m, m + ih * 0.78, iw, ih * 0.2);
}

fn price_barcode(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.centre("Product name", m, m, iw, ih * 0.2);
    s.barcode(
        BarcodeFormat::Ean13,
        "8901234567890",
        m + iw * 0.06,
        m + ih * 0.23,
        iw * 0.88,
        ih * 0.5,
    );
    s.heading("MRP ₹ 149.00", m, m + ih * 0.78, iw, ih * 0.22);
}

/// Packaged-goods declaration (India legal metrology layout).
fn mrp_declaration(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.frame();
    let (x, w) = (m * 1.5, iw - m);
    s.bold("Product name", x, m * 1.4, w, ih * 0.13);
    s.table(
        "MRP (incl. of all taxes)\t₹ 499.00\nNet quantity\t1 N\nMonth & year of mfg.\t01/2026\nCountry of origin\tIndia",
        x,
        m + ih * 0.18,
        w,
        ih * 0.44,
    );
    s.para("Mfd. & marketed by: Your company, address, city – 000000\nCustomer care: 00000 00000 · care@example.com", x, m + ih * 0.65, w, ih * 0.33, (ih * 0.055).max(1.4));
}

fn offer(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.band("OFFER", m, m, iw, ih * 0.3);
    s.heading("20% OFF", m, m + ih * 0.34, iw, ih * 0.42);
    s.centre("Was ₹ 250   Now ₹ 200", m, m + ih * 0.78, iw, ih * 0.2);
}

fn shelf_edge(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.bold("Product name 500 g", m, m, iw * 0.6, ih * 0.34);
    s.text("₹ 39.80 / 100 g", m, m + ih * 0.4, iw * 0.6, ih * 0.22);
    s.code128("100234", m + iw * 0.04, m + ih * 0.66, iw * 0.42, ih * 0.34)
        .human_readable = false;
    s.heading("₹ 199", m + iw * 0.62, m, iw * 0.38, ih);
}

fn sku(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.code128("000123", m + iw * 0.12, m, iw * 0.76, ih * 0.72);
    s.centre("Product name", m, m + ih * 0.78, iw, ih * 0.22);
}

/// Kitchen prep label: item, made and use-by dates.
fn food_dates(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.bold("Item name", m, m, iw, ih * 0.26);
    s.hline(m, m + ih * 0.3, iw);
    s.text("Made", m, m + ih * 0.34, iw * 0.3, ih * 0.18);
    s.date(
        "%d-%m-%Y",
        m + iw * 0.32,
        m + ih * 0.34,
        iw * 0.68,
        ih * 0.18,
    );
    s.text("Use by", m, m + ih * 0.56, iw * 0.3, ih * 0.18);
    s.bold(
        "{{date+3d:%d-%m-%Y}}",
        m + iw * 0.32,
        m + ih * 0.56,
        iw * 0.68,
        ih * 0.18,
    );
    s.text("By: ____", m, m + ih * 0.8, iw, ih * 0.18);
}

fn food_pack(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.frame();
    let (x, w) = (m * 1.5, iw - m);
    s.heading("Product name", x, m * 1.4, w, ih * 0.13);
    s.centre("Net wt. 250 g", x, m + ih * 0.17, w, ih * 0.08);
    s.para(
        "Ingredients: wheat flour, sugar, butter, milk solids, salt.",
        x,
        m + ih * 0.28,
        w,
        ih * 0.2,
        (ih * 0.055).max(1.4),
    );
    s.table("Pkd. on\t{{date:%d/%m/%Y}}\nBest before\t{{date+6m:%d/%m/%Y}}\nMRP\t₹ 120.00\nFSSAI Lic.\t00000000000000", x, m + ih * 0.5, w, ih * 0.36);
    s.centre("Store in a cool, dry place", x, m + ih * 0.88, w, ih * 0.08);
}

fn veg_mark(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    let side = ih.min(iw * 0.3);
    s.shape(
        ShapeKind::Rectangle,
        m,
        m + (ih - side) / 2.,
        side,
        side,
        false,
    );
    s.shape(
        ShapeKind::Ellipse,
        m + side * 0.25,
        m + (ih - side) / 2. + side * 0.25,
        side * 0.5,
        side * 0.5,
        true,
    );
    let x = m + side + m;
    s.bold("Dish name", x, m + ih * 0.08, iw - side - m, ih * 0.4);
    s.text(
        "₹ 120  ·  Serves 1",
        x,
        m + ih * 0.56,
        iw - side - m,
        ih * 0.3,
    );
}

fn allergens(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.band("ALLERGENS", m, m, iw, ih * 0.26);
    s.para(
        "Contains: milk, wheat, nuts.\nMay contain traces of soy.",
        m,
        m + ih * 0.32,
        iw,
        ih * 0.66,
        (ih * 0.16).max(1.6),
    );
}

fn day_dot(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.band("{{date:%a}}", m, m, iw, ih * 0.5);
    s.centre("Opened {{date:%d/%m}}", m, m + ih * 0.56, iw, ih * 0.2);
    s.centre("Use by {{date+2d:%d/%m}}", m, m + ih * 0.78, iw, ih * 0.2);
}

fn jar(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.frame();
    s.heading("Homemade", m * 2., m + ih * 0.1, iw - m * 2., ih * 0.18);
    s.heading("Mango pickle", m * 2., m + ih * 0.32, iw - m * 2., ih * 0.3);
    s.centre(
        "Made {{date:%b %Y}}",
        m * 2.,
        m + ih * 0.7,
        iw - m * 2.,
        ih * 0.18,
    );
}

/// Jewellery tag: the printable flag of a rat-tail or dumbbell tag. The tail stays blank.
fn jewel_tail(s: &mut Sheet) {
    let m = s.m;
    // The flag takes the first part of the long side; the rest is the tail.
    let (fw, fh) = if s.w >= s.h {
        (s.w * 0.42, s.h)
    } else {
        (s.w, s.h * 0.42)
    };
    let (iw, ih) = (fw - 2. * m, fh - 2. * m);
    if s.w >= s.h {
        // The bars get the larger share: finer ones do not scan.
        // The words end well before them: a scanner needs clear space there.
        let half = iw * 0.38;
        s.bold("22K 916", m, m, half, ih * 0.3);
        s.text("G.Wt 3.450", m, m + ih * 0.36, half, ih * 0.28);
        s.text("N.Wt 3.280", m, m + ih * 0.68, half, ih * 0.28);
        let x = m + iw * 0.47;
        let half = iw * 0.53;
        s.code128("4501", x, m, half, ih * 0.56).human_readable = false;
        s.centre("4501", x, m + ih * 0.64, half, ih * 0.32);
    } else {
        s.heading("22K 916", m, m, iw, ih * 0.16);
        let side = (ih * 0.3).min(iw);
        s.qr("RNG-4501", m + (iw - side) / 2., m + ih * 0.2, side);
        s.centre("RNG-4501", m, m + ih * 0.54, iw, ih * 0.13);
        s.text("G.Wt 3.450", m, m + ih * 0.7, iw, ih * 0.13);
        s.text("N.Wt 3.280", m, m + ih * 0.85, iw, ih * 0.13);
    }
}

/// Dumbbell tag: two printable pads joined by a thin neck.
fn jewel_dumbbell(s: &mut Sheet) {
    let m = s.m;
    let pad = s.w * 0.3;
    let (pw, ih) = (pad - 2. * m, s.ih());
    s.bold("22K 916", m, m, pw, ih * 0.3);
    s.text("G 3.450 g", m, m + ih * 0.36, pw, ih * 0.28);
    s.text("N 3.280 g", m, m + ih * 0.68, pw, ih * 0.28);
    let x = s.w - pad + m;
    s.code128("4501", x + pw * 0.08, m, pw * 0.84, ih * 0.58).human_readable = false;
    s.centre("₹ 24,950", x, m + ih * 0.66, pw, ih * 0.32);
}

fn jewel_card(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.heading("GOLD RING", m, m, iw, ih * 0.2);
    s.centre("22K (916) · BIS Hallmark", m, m + ih * 0.22, iw, ih * 0.13);
    s.table(
        "Gross wt.\t3.450 g\nNet wt.\t3.280 g\nHUID\tA916B2",
        m,
        m + ih * 0.4,
        iw * 0.56,
        ih * 0.6,
    );
    let side = (ih * 0.56).min(iw * 0.38);
    s.qr("RNG-916-450", m + iw - side, m + ih * 0.42, side);
}

fn jewel_price(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.centre("Silver chain 925", m, m, iw, ih * 0.24);
    s.heading("₹ 2,450", m, m + ih * 0.27, iw, ih * 0.38);
    s.code128("0925", m + iw * 0.1, m + ih * 0.7, iw * 0.8, ih * 0.3)
        .human_readable = false;
}

/// Garment swing tag.
fn garment(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.heading("BRAND", m, m, iw, ih * 0.12);
    s.centre("Cotton shirt · Slim fit", m, m + ih * 0.14, iw, ih * 0.07);
    s.table(
        "Size\tL\nColour\tNavy\nStyle\tSH-1042",
        m,
        m + ih * 0.25,
        iw,
        ih * 0.27,
    );
    s.heading("MRP ₹ 1,299", m, m + ih * 0.56, iw, ih * 0.11);
    s.centre("incl. of all taxes", m, m + ih * 0.67, iw, ih * 0.05);
    s.barcode(
        BarcodeFormat::Ean13,
        "2400012345676",
        m + iw * 0.04,
        m + ih * 0.76,
        iw * 0.92,
        ih * 0.24,
    );
}

fn size_strip(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.band("L", m, m, ih, ih);
    s.bold("Size L · 40", m + ih + m, m, iw - ih - m, ih * 0.5);
    s.text(
        "Chest 102 cm",
        m + ih + m,
        m + ih * 0.55,
        iw - ih - m,
        ih * 0.4,
    );
}

fn care(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.heading("100% COTTON", m, m, iw, ih * 0.2);
    s.hline(m, m + ih * 0.24, iw);
    s.para(
        "Machine wash cold.\nDo not bleach.\nDry in shade.\nWarm iron.",
        m,
        m + ih * 0.28,
        iw,
        ih * 0.56,
        (ih * 0.1).max(1.5),
    );
    s.centre("Made in India", m, m + ih * 0.86, iw, ih * 0.13);
}

/// Cable flag: the same text on both halves so it reads from either side once wrapped.
fn cable_flag(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    let half = ih / 2. - m * 0.4;
    for y in [m, m + ih / 2. + m * 0.4] {
        s.bold("SW1 / P12", m, y, iw, half * 0.56);
        s.text("To: Rack A – U07", m, y + half * 0.6, iw, half * 0.38);
    }
    s.hline(0., s.h / 2., s.w).stroke_mm = 0.2;
}

/// Wrap-around cable label: text at the head, the rest wraps over itself.
fn cable_wrap(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    let head = ih * 0.4;
    s.heading("LINE A · PORT 01", m, m, iw, head * 0.5);
    s.centre("To: Switch 3 / U12", m, m + head * 0.54, iw, head * 0.4);
    s.hline(m, m + head + m * 0.5, iw);
}

fn cable_id(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.band("A-{{serial:001}}", m, m, iw * 0.44, ih);
    s.bold("A-{{serial:001}}", m + iw * 0.5, m, iw * 0.5, ih)
        .style
        .align = Align::Center;
}

fn patch_panel(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.table(
        "1\t2\t3\t4\t5\t6\t7\t8\nD-01\tD-02\tD-03\tD-04\tD-05\tD-06\tD-07\tD-08",
        m,
        m,
        iw,
        ih,
    )
    .style
    .align = Align::Center;
}

fn network_port(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.heading("WI-FI", m, m, iw, ih * 0.2);
    let side = (ih * 0.72).min(iw * 0.42);
    s.qr(
        "WIFI:T:WPA;S:MyNetwork;P:password;;",
        m,
        m + ih * 0.26,
        side,
    );
    let x = m + side + m;
    s.text("Network", x, m + ih * 0.28, iw - side - m, ih * 0.13);
    s.bold("MyNetwork", x, m + ih * 0.42, iw - side - m, ih * 0.18);
    s.text("Password", x, m + ih * 0.64, iw - side - m, ih * 0.13);
    s.bold("password", x, m + ih * 0.78, iw - side - m, ih * 0.18);
}

fn storage_box(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.frame();
    s.heading("KITCHEN", m * 1.5, m + ih * 0.08, iw - m, ih * 0.34);
    s.hline(m * 2., m + ih * 0.48, iw - m * 2.);
    s.centre("Shelf B · Box 3", m * 1.5, m + ih * 0.56, iw - m, ih * 0.22);
    s.centre(
        "Spices, lentils, flour",
        m * 1.5,
        m + ih * 0.8,
        iw - m,
        ih * 0.15,
    );
}

fn contents_list(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.band("CONTENTS", m, m, iw, ih * 0.16);
    s.para(
        "• Winter clothes\n• Blankets\n• Spare pillows\n• Curtains",
        m,
        m + ih * 0.22,
        iw,
        ih * 0.6,
        (ih * 0.1).max(1.6),
    );
    s.text("Packed {{date:%d-%m-%Y}}", m, m + ih * 0.86, iw, ih * 0.12);
}

fn spice(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.heading("TURMERIC", m, m + ih * 0.08, iw, ih * 0.5);
    s.centre("Filled {{date:%b %Y}}", m, m + ih * 0.66, iw, ih * 0.26);
}

fn name_tag(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.band("HELLO, MY NAME IS", m, m, iw, ih * 0.26);
    s.heading("Your name", m, m + ih * 0.34, iw, ih * 0.44);
    s.centre("Company / role", m, m + ih * 0.82, iw, ih * 0.16);
}

fn file_spine(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.frame();
    if s.w >= s.h {
        s.heading("PROJECT FILES", m * 1.5, m + ih * 0.1, iw - m, ih * 0.4);
        s.centre(
            "2026 — Archive 03",
            m * 1.5,
            m + ih * 0.58,
            iw - m,
            ih * 0.3,
        );
    } else {
        s.band("2026", m * 1.5, m * 1.5, iw - m, ih * 0.1);
        let e = s.heading("PROJECT FILES", m * 1.5, m + ih * 0.16, iw - m, ih * 0.62);
        e.rotation = 90;
        e.font_mm = (iw * 0.5).clamp(2., 20.);
        s.heading("03", m * 1.5, m + ih * 0.84, iw - m, ih * 0.12);
    }
}

fn folder_tab(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.bold("Invoices 2026", m, m, iw, ih * 0.58);
    s.text("Apr – Jun", m, m + ih * 0.62, iw, ih * 0.36);
}

fn document_qr(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    let side = ih.min(iw * 0.4);
    s.qr("DOC-2026-0001", m + iw - side, m + (ih - side) / 2., side);
    s.bold("DOC-2026-0001", m, m + ih * 0.06, iw - side - m, ih * 0.3);
    s.text(
        "Received {{date:%d-%m-%Y}}",
        m,
        m + ih * 0.42,
        iw - side - m,
        ih * 0.22,
    );
    s.text("Dept: Accounts", m, m + ih * 0.7, iw - side - m, ih * 0.22);
}

fn asset(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.band("PROPERTY OF YOUR COMPANY", m, m, iw, ih * 0.22);
    s.code128(
        "AST000123",
        m + iw * 0.04,
        m + ih * 0.3,
        iw * 0.92,
        ih * 0.44,
    )
    .human_readable = false;
    s.heading("ASSET-000123", m, m + ih * 0.78, iw, ih * 0.22);
}

fn asset_qr(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    let side = ih.min(iw * 0.42);
    s.qr(
        "https://example.com/asset/000123",
        m,
        m + (ih - side) / 2.,
        side,
    );
    let x = m + side + m;
    let w = iw - side - m;
    s.text("IT ASSET", x, m + ih * 0.04, w, ih * 0.18);
    s.bold("A-000123", x, m + ih * 0.26, w, ih * 0.32);
    s.text("Laptop · Finance", x, m + ih * 0.64, w, ih * 0.16);
    s.text("Do not remove", x, m + ih * 0.82, w, ih * 0.16);
}

fn asset_serial(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.centre("Your company", m, m, iw, ih * 0.24);
    s.heading("No. {{serial:000001}}", m, m + ih * 0.28, iw, ih * 0.38);
    s.code128(
        "{{serial:000001}}",
        m + iw * 0.1,
        m + ih * 0.7,
        iw * 0.8,
        ih * 0.3,
    )
    .human_readable = false;
}

fn calibration(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.band("CALIBRATED", m, m, iw, ih * 0.24);
    s.table(
        "ID\tINS-0042\nDate\t{{date:%d-%m-%Y}}\nDue\t{{date+1y:%d-%m-%Y}}\nBy\t",
        m,
        m + ih * 0.3,
        iw,
        ih * 0.7,
    );
}

/// Rack / bin location with a check digit style code.
fn location(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.heading("A-03-02", m, m, iw * 0.6, ih * 0.6);
    s.centre("Aisle · Bay · Level", m, m + ih * 0.66, iw * 0.6, ih * 0.3);
    s.code128("A0302", m + iw * 0.64, m, iw * 0.36, ih);
}

fn location_arrow(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    let side = ih.min(iw * 0.18);
    s.shape(ShapeKind::Arrow, m, m + (ih - side) / 2., side, side, true)
        .rotation = 270;
    s.heading("B-12-04", m + side + m, m, iw * 0.42, ih);
    s.code128(
        "B1204",
        m + side + iw * 0.5,
        m + ih * 0.1,
        iw * 0.46 - side,
        ih * 0.8,
    );
}

fn pallet(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.frame();
    let (x, w) = (m * 1.5, iw - m);
    s.heading("PALLET", x, m * 1.4, w, ih * 0.09);
    s.table(
        "Product\tItem name\nSKU\tSKU-000123\nBatch\tB2026-01\nQty\t48 cartons\nGross wt.\t420 kg",
        x,
        m + ih * 0.14,
        w,
        ih * 0.4,
    );
    s.code128(
        "00089012340000000015",
        x + w * 0.03,
        m + ih * 0.6,
        w * 0.94,
        ih * 0.26,
    );
    s.centre("Received {{date:%d-%m-%Y}}", x, m + ih * 0.9, w, ih * 0.07);
}

fn material(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.bold("Hex bolt M6 × 30", m, m, iw, ih * 0.26);
    s.text("Material: Steel 8.8", m, m + ih * 0.3, iw * 0.56, ih * 0.17);
    s.text("Qty: 500 pcs", m, m + ih * 0.5, iw * 0.56, ih * 0.17);
    s.text("Bin: C-07", m, m + ih * 0.7, iw * 0.56, ih * 0.17);
    s.code128("006030", m + iw * 0.6, m + ih * 0.32, iw * 0.36, ih * 0.62);
}

fn batch(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.table(
        "Batch\tB2026-01\nMfg.\t{{date:%d/%m/%Y}}\nExp.\t{{date+2y:%d/%m/%Y}}\nQty\t100",
        m,
        m,
        iw,
        ih,
    );
}

fn qc(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.band("QC PASSED", m, m, iw, ih * 0.44);
    s.text("Date {{date:%d-%m-%Y}}", m, m + ih * 0.52, iw, ih * 0.2);
    s.text("Inspector: ____", m, m + ih * 0.76, iw, ih * 0.2);
}

fn hold(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.frame();
    s.band("ON HOLD", m * 1.5, m * 1.5, iw - m, ih * 0.36);
    s.text(
        "Reason: ________________",
        m * 1.5,
        m + ih * 0.48,
        iw - m,
        ih * 0.2,
    );
    s.text(
        "Date {{date:%d-%m-%Y}}   By ____",
        m * 1.5,
        m + ih * 0.74,
        iw - m,
        ih * 0.2,
    );
}

fn tested(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.band("TESTED OK", m, m, iw, ih * 0.34);
    s.table(
        "Voltage\t230 V\nDate\t{{date:%d-%m-%Y}}\nNext test\t{{date+1y:%d-%m-%Y}}",
        m,
        m + ih * 0.4,
        iw,
        ih * 0.6,
    );
}

fn danger(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.frame();
    let side = (ih * 0.8).min(iw * 0.3);
    s.shape(
        ShapeKind::Triangle,
        m * 1.6,
        m + (ih - side) / 2.,
        side,
        side,
        false,
    )
    .stroke_mm = (side * 0.08).clamp(0.4, 2.);
    s.heading(
        "!",
        m * 1.6,
        m + (ih - side) / 2. + side * 0.3,
        side,
        side * 0.6,
    );
    let x = m * 2. + side + m;
    s.bold("DANGER", x, m + ih * 0.1, iw - side - m * 2.6, ih * 0.38);
    s.text(
        "High voltage · 415 V",
        x,
        m + ih * 0.56,
        iw - side - m * 2.6,
        ih * 0.26,
    );
}

fn panel(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.band("DB-2", m, m, iw * 0.28, ih);
    s.bold(
        "Lighting – 1st floor",
        m + iw * 0.32,
        m,
        iw * 0.68,
        ih * 0.5,
    );
    s.text(
        "MCB 16 A · Phase R",
        m + iw * 0.32,
        m + ih * 0.55,
        iw * 0.68,
        ih * 0.4,
    );
}

fn appliance(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.frame();
    let (x, w) = (m * 1.5, iw - m);
    s.bold("Model LM-200", x, m * 1.4, w, ih * 0.16);
    s.table(
        "Input\t230 V ~ 50 Hz\nPower\t1200 W\nSerial\tLM200-000123\nMfg.\t01/2026",
        x,
        m + ih * 0.22,
        w * 0.62,
        ih * 0.74,
    );
    let side = (ih * 0.62).min(w * 0.33);
    s.qr("LM200-000123", x + w - side, m + ih * 0.28, side);
}

fn warranty(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.band("WARRANTY", m, m, iw, ih * 0.3);
    s.centre("Void if removed", m, m + ih * 0.36, iw, ih * 0.24);
    s.centre("Sold {{date:%d-%m-%Y}}", m, m + ih * 0.66, iw, ih * 0.26);
}

fn service(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.heading("SERVICE RECORD", m, m, iw, ih * 0.2);
    s.table("Serviced\t{{date:%d-%m-%Y}}\nNext due\t{{date+6m:%d-%m-%Y}}\nTechnician\t\nPhone\t00000 00000", m, m + ih * 0.26, iw, ih * 0.74);
}

fn sample(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    let side = ih.min(iw * 0.36);
    s.barcode(
        BarcodeFormat::DataMatrix,
        "S-0042",
        m + iw - side,
        m + (ih - side) / 2.,
        side,
        side,
    );
    let w = iw - side - m;
    s.bold("Sample S-0042", m, m, w, ih * 0.3);
    s.text("Patient / source: ____", m, m + ih * 0.36, w, ih * 0.2);
    s.text(
        "Taken {{date:%d-%m-%Y}} {{time:%H:%M}}",
        m,
        m + ih * 0.6,
        w,
        ih * 0.18,
    );
    s.text("By: ____", m, m + ih * 0.8, w, ih * 0.18);
}

fn vial(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.bold("S-{{serial:0001}}", m, m, iw, ih * 0.54);
    s.date("%d-%m-%y", m, m + ih * 0.58, iw, ih * 0.4);
}

fn medicine(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.frame();
    let (x, w) = (m * 1.5, iw - m);
    s.bold("Patient name", x, m * 1.4, w, ih * 0.17);
    s.text("Medicine · strength", x, m + ih * 0.24, w, ih * 0.15);
    s.table(
        "Morning\tNoon\tNight\n1\t0\t1",
        x,
        m + ih * 0.44,
        w,
        ih * 0.32,
    )
    .style
    .align = Align::Center;
    s.text("After food · 5 days", x, m + ih * 0.8, w, ih * 0.15);
}

fn chemical(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.heading("Ethanol 70%", m, m, iw, ih * 0.26);
    s.band("FLAMMABLE", m, m + ih * 0.3, iw, ih * 0.22);
    s.text("Opened {{date:%d-%m-%Y}}", m, m + ih * 0.58, iw, ih * 0.18);
    s.text("Expiry ____   By ____", m, m + ih * 0.8, iw, ih * 0.18);
}

fn student(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.frame();
    let (x, w) = (m * 1.6, iw - m * 1.2);
    s.text("Name: ________________", x, m + ih * 0.06, w, ih * 0.2);
    s.text("Class: ____   Sec: ____", x, m + ih * 0.3, w, ih * 0.2);
    s.text("Subject: _____________", x, m + ih * 0.54, w, ih * 0.2);
    s.text("School: ______________", x, m + ih * 0.78, w, ih * 0.18);
}

fn belongs_to(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.centre("This belongs to", m, m, iw, ih * 0.3);
    s.heading("Your name", m, m + ih * 0.34, iw, ih * 0.62);
}

fn library_book(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.centre("School library", m, m, iw, ih * 0.2);
    s.code128(
        "LIB{{serial:00001}}",
        m + iw * 0.05,
        m + ih * 0.24,
        iw * 0.9,
        ih * 0.5,
    );
    s.centre("Return within 14 days", m, m + ih * 0.82, iw, ih * 0.17);
}

fn timetable(s: &mut Sheet) {
    let (m, iw, ih) = (s.m, s.iw(), s.ih());
    s.table(
        "\tMon\tTue\tWed\tThu\tFri\n1\t\t\t\t\t\n2\t\t\t\t\t\n3\t\t\t\t\t\n4\t\t\t\t\t",
        m,
        m,
        iw,
        ih,
    )
    .style
    .align = Align::Center;
}

/// Round layouts keep clear of the corners a circle cuts off.
fn round_text(s: &mut Sheet) {
    let d = s.w.min(s.h);
    let (x, w) = (d * 0.15, d * 0.7);
    s.heading("Thank you", x, d * 0.3, w, d * 0.22);
    s.centre("for your order", x, d * 0.54, w, d * 0.13);
}

fn round_seal(s: &mut Sheet) {
    let d = s.w.min(s.h);
    let k = d * 0.06;
    s.shape(ShapeKind::Ellipse, k, k, d - 2. * k, d - 2. * k, false);
    let mut arc = Element::new(
        Kind::ArcText,
        "QUALITY CHECKED",
        d * 0.14,
        d * 0.13,
        d * 0.72,
        d * 0.36,
    );
    arc.font_mm = (d * 0.1).max(1.6);
    arc.arc_degrees = 150.;
    arc.style.bold = true;
    s.push(arc);
    s.heading("OK", d * 0.25, d * 0.44, d * 0.5, d * 0.24);
    s.date("%d-%m-%Y", d * 0.22, d * 0.7, d * 0.56, d * 0.1)
        .style
        .align = Align::Center;
}

fn round_qr(s: &mut Sheet) {
    let d = s.w.min(s.h);
    let side = d * 0.52;
    s.qr("https://example.com", (d - side) / 2., d * 0.16, side);
    s.centre("Scan me", d * 0.2, d * 0.72, d * 0.6, d * 0.12);
}

fn round_price(s: &mut Sheet) {
    let d = s.w.min(s.h);
    s.centre("ONLY", d * 0.25, d * 0.2, d * 0.5, d * 0.14);
    s.heading("₹ 99", d * 0.14, d * 0.36, d * 0.72, d * 0.3);
    s.centre("each", d * 0.3, d * 0.68, d * 0.4, d * 0.12);
}

fn round_bottle(s: &mut Sheet) {
    let d = s.w.min(s.h);
    let k = d * 0.06;
    s.shape(ShapeKind::Ellipse, k, k, d - 2. * k, d - 2. * k, false);
    s.centre("Homemade", d * 0.24, d * 0.22, d * 0.52, d * 0.12);
    s.heading("Rose syrup", d * 0.16, d * 0.38, d * 0.68, d * 0.22);
    s.centre("{{date:%b %Y}}", d * 0.26, d * 0.66, d * 0.48, d * 0.12);
}

fn round_number(s: &mut Sheet) {
    let d = s.w.min(s.h);
    s.heading("{{serial:01}}", d * 0.16, d * 0.26, d * 0.68, d * 0.48);
}

// ---------------------------------------------------------------------------
// The list.
// ---------------------------------------------------------------------------

struct Design {
    category: &'static str,
    /// Short id within the category, and the name shown.
    slug: &'static str,
    name: &'static str,
    layout: Layout,
    /// Stock sizes in mm, width × height. The first is the one shown under Popular.
    sizes: &'static [(f32, f32)],
    popular: bool,
}

const fn d(
    category: &'static str,
    slug: &'static str,
    name: &'static str,
    layout: Layout,
    sizes: &'static [(f32, f32)],
) -> Design {
    Design {
        category,
        slug,
        name,
        layout,
        sizes,
        popular: false,
    }
}
const fn star(
    category: &'static str,
    slug: &'static str,
    name: &'static str,
    layout: Layout,
    sizes: &'static [(f32, f32)],
) -> Design {
    Design {
        category,
        slug,
        name,
        layout,
        sizes,
        popular: true,
    }
}

const DESIGNS: &[Design] = &[
    // General
    d(
        "general",
        "blank",
        "Plain label",
        simple,
        &[
            (20., 15.),
            (25., 15.),
            (30., 20.),
            (40., 30.),
            (50., 25.),
            (50., 30.),
            (50., 50.),
            (60., 40.),
            (75., 50.),
            (80., 50.),
            (100., 50.),
            (100., 100.),
            (100., 150.),
        ],
    ),
    d(
        "general",
        "two-line",
        "Title and line",
        two_lines,
        &[(40., 20.), (50., 25.), (60., 40.), (100., 50.)],
    ),
    star(
        "general",
        "barcode",
        "Name and barcode",
        text_barcode,
        &[(50., 30.), (40., 30.), (60., 40.), (50., 25.), (100., 50.)],
    ),
    star(
        "general",
        "qr",
        "QR code with text",
        text_qr,
        &[(50., 30.), (40., 20.), (60., 40.), (75., 50.)],
    ),
    d(
        "general",
        "notice",
        "Framed notice",
        framed_title,
        &[(60., 40.), (100., 50.), (100., 100.)],
    ),
    d(
        "general",
        "name-tag",
        "Name badge",
        name_tag,
        &[(75., 50.), (80., 50.), (100., 70.)],
    ),
    // Shipping
    star(
        "shipping",
        "parcel",
        "Parcel label",
        parcel,
        &[(100., 150.), (75., 100.), (76., 130.), (100., 100.)],
    ),
    d(
        "shipping",
        "parcel-wide",
        "Parcel label, wide",
        parcel_wide,
        &[(100., 50.), (100., 60.), (100., 75.), (80., 50.)],
    ),
    star(
        "shipping",
        "address",
        "Address",
        address,
        &[(75., 50.), (60., 40.), (100., 50.), (80., 50.)],
    ),
    d(
        "shipping",
        "return",
        "Return address",
        return_address,
        &[(50., 25.), (60., 40.), (50., 30.)],
    ),
    d(
        "shipping",
        "fragile",
        "Fragile",
        fragile,
        &[(100., 50.), (75., 50.), (100., 100.), (60., 40.)],
    ),
    d(
        "shipping",
        "this-side-up",
        "This side up",
        this_side_up,
        &[(100., 50.), (100., 100.), (75., 50.)],
    ),
    d(
        "shipping",
        "packing-list",
        "Packing list",
        packing_slip,
        &[(100., 150.), (75., 100.)],
    ),
    d(
        "shipping",
        "box-count",
        "Box 1 of N",
        box_count,
        &[(60., 40.), (100., 50.), (75., 50.)],
    ),
    // Retail
    star(
        "retail",
        "price",
        "Price with barcode",
        price,
        &[(50., 30.), (60., 40.), (50., 25.), (40., 30.), (75., 50.)],
    ),
    d(
        "retail",
        "price-small",
        "Price tag",
        price_small,
        &[(30., 20.), (25., 15.), (40., 20.), (40., 30.)],
    ),
    d(
        "retail",
        "barcode-price",
        "Barcode and MRP",
        price_barcode,
        &[(50., 25.), (40., 30.), (38., 25.), (60., 40.)],
    ),
    star(
        "retail",
        "mrp",
        "MRP declaration",
        mrp_declaration,
        &[(60., 40.), (75., 50.), (50., 50.), (100., 50.)],
    ),
    d(
        "retail",
        "offer",
        "Offer",
        offer,
        &[(50., 30.), (60., 40.), (40., 30.)],
    ),
    d(
        "retail",
        "shelf",
        "Shelf edge",
        shelf_edge,
        &[(60., 30.), (70., 30.), (80., 40.), (50., 25.)],
    ),
    d(
        "retail",
        "sku",
        "SKU barcode",
        sku,
        &[(40., 20.), (50., 25.), (38., 25.), (30., 20.)],
    ),
    // Food
    star(
        "food",
        "dates",
        "Made / use by",
        food_dates,
        &[(50., 30.), (40., 30.), (60., 40.), (50., 50.)],
    ),
    d(
        "food",
        "pack",
        "Packed food",
        food_pack,
        &[(60., 80.), (75., 100.), (50., 75.), (100., 100.)],
    ),
    d(
        "food",
        "dish",
        "Dish with veg mark",
        veg_mark,
        &[(50., 25.), (60., 30.), (40., 20.)],
    ),
    d(
        "food",
        "allergens",
        "Allergens",
        allergens,
        &[(50., 30.), (60., 40.), (40., 30.)],
    ),
    d(
        "food",
        "day",
        "Day label",
        day_dot,
        &[(40., 30.), (30., 30.), (50., 30.)],
    ),
    d(
        "food",
        "jar",
        "Jar label",
        jar,
        &[(60., 40.), (50., 30.), (75., 50.), (50., 50.)],
    ),
    // Jewellery
    star(
        "jewellery",
        "tail",
        "Rat-tail tag",
        jewel_tail,
        &[
            (72., 11.),
            (80., 15.),
            (100., 14.),
            (100., 12.),
            (68., 10.),
            (15., 80.),
            (14., 100.),
        ],
    ),
    d(
        "jewellery",
        "dumbbell",
        "Dumbbell tag",
        jewel_dumbbell,
        &[(85., 13.), (85., 15.), (80., 12.)],
    ),
    d(
        "jewellery",
        "card",
        "Hallmark card",
        jewel_card,
        &[(50., 30.), (60., 40.), (46., 30.)],
    ),
    d(
        "jewellery",
        "price",
        "Price tag",
        jewel_price,
        &[(25., 30.), (30., 25.), (20., 20.), (25., 15.)],
    ),
    // Clothing
    star(
        "clothing",
        "garment",
        "Garment tag",
        garment,
        &[(40., 70.), (50., 80.), (40., 60.), (50., 100.)],
    ),
    d(
        "clothing",
        "size",
        "Size strip",
        size_strip,
        &[(50., 15.), (40., 15.), (60., 20.)],
    ),
    d(
        "clothing",
        "care",
        "Care label",
        care,
        &[(30., 50.), (40., 60.), (30., 60.)],
    ),
    // Cable
    star(
        "cable",
        "flag",
        "Cable flag",
        cable_flag,
        &[(50., 70.), (50., 73.), (38., 50.), (30., 60.), (25., 76.)],
    ),
    d(
        "cable",
        "wrap",
        "Wrap-around",
        cable_wrap,
        &[(25., 38.), (25., 76.), (30., 60.), (38., 76.)],
    ),
    d(
        "cable",
        "id",
        "Numbered pair",
        cable_id,
        &[(40., 12.), (50., 15.), (30., 10.), (45., 12.)],
    ),
    d(
        "cable",
        "patch",
        "Patch panel strip",
        patch_panel,
        &[(100., 15.), (100., 12.), (80., 15.)],
    ),
    d(
        "cable",
        "wifi",
        "Wi-Fi sign-in",
        network_port,
        &[(60., 40.), (50., 30.), (75., 50.)],
    ),
    // Storage
    star(
        "storage",
        "box",
        "Storage box",
        storage_box,
        &[(75., 50.), (60., 40.), (100., 50.), (100., 100.)],
    ),
    d(
        "storage",
        "contents",
        "Contents list",
        contents_list,
        &[(60., 80.), (75., 100.), (50., 75.)],
    ),
    d(
        "storage",
        "spice",
        "Spice jar",
        spice,
        &[(40., 20.), (50., 25.), (30., 20.), (40., 30.)],
    ),
    d(
        "storage",
        "belongs",
        "Belongs to",
        belongs_to,
        &[(40., 20.), (50., 15.), (50., 25.), (30., 15.)],
    ),
    // Office
    d(
        "office",
        "spine",
        "File spine",
        file_spine,
        &[(100., 50.), (30., 100.), (50., 150.), (25., 100.)],
    ),
    d(
        "office",
        "folder",
        "Folder tab",
        folder_tab,
        &[(50., 15.), (60., 20.), (40., 15.), (75., 20.)],
    ),
    d(
        "office",
        "document",
        "Document tracking",
        document_qr,
        &[(50., 25.), (60., 30.), (50., 30.)],
    ),
    // Asset
    star(
        "asset",
        "barcode",
        "Asset tag",
        asset,
        &[(50., 25.), (50.8, 25.4), (40., 20.), (60., 30.)],
    ),
    d(
        "asset",
        "qr",
        "Asset tag with QR",
        asset_qr,
        &[(50., 25.), (40., 20.), (60., 30.), (50., 30.)],
    ),
    d(
        "asset",
        "numbered",
        "Numbered asset",
        asset_serial,
        &[(40., 20.), (50., 25.), (30., 20.)],
    ),
    d(
        "asset",
        "calibration",
        "Calibration",
        calibration,
        &[(40., 30.), (50., 30.), (38., 25.)],
    ),
    // Warehouse
    star(
        "warehouse",
        "location",
        "Rack location",
        location,
        &[(100., 50.), (75., 50.), (60., 40.), (100., 30.), (80., 40.)],
    ),
    d(
        "warehouse",
        "location-arrow",
        "Location with arrow",
        location_arrow,
        &[(100., 30.), (100., 50.), (80., 30.)],
    ),
    d(
        "warehouse",
        "pallet",
        "Pallet",
        pallet,
        &[(100., 150.), (100., 100.)],
    ),
    d(
        "warehouse",
        "material",
        "Material bin",
        material,
        &[(60., 40.), (75., 50.), (50., 30.), (100., 50.)],
    ),
    d(
        "warehouse",
        "batch",
        "Batch and expiry",
        batch,
        &[(40., 30.), (50., 30.), (50., 25.), (60., 40.)],
    ),
    d(
        "warehouse",
        "qc",
        "QC passed",
        qc,
        &[(40., 30.), (50., 30.), (30., 20.)],
    ),
    d(
        "warehouse",
        "hold",
        "On hold",
        hold,
        &[(75., 50.), (100., 50.), (60., 40.)],
    ),
    // Electrical
    d(
        "electrical",
        "tested",
        "Tested OK",
        tested,
        &[(40., 30.), (50., 30.), (38., 25.)],
    ),
    d(
        "electrical",
        "danger",
        "Danger",
        danger,
        &[(75., 50.), (100., 50.), (60., 40.), (50., 25.)],
    ),
    d(
        "electrical",
        "panel",
        "Panel / circuit",
        panel,
        &[(50., 15.), (60., 20.), (40., 12.), (75., 20.)],
    ),
    d(
        "electrical",
        "rating",
        "Rating plate",
        appliance,
        &[(60., 40.), (75., 50.), (50., 30.)],
    ),
    d(
        "electrical",
        "warranty",
        "Warranty seal",
        warranty,
        &[(40., 20.), (30., 20.), (50., 25.)],
    ),
    d(
        "electrical",
        "service",
        "Service record",
        service,
        &[(50., 30.), (60., 40.), (40., 30.)],
    ),
    // Lab
    d(
        "lab",
        "sample",
        "Sample",
        sample,
        &[(50., 25.), (60., 30.), (50., 30.), (40., 20.)],
    ),
    d(
        "lab",
        "vial",
        "Vial",
        vial,
        &[(25., 10.), (30., 12.), (20., 10.), (25., 15.)],
    ),
    d(
        "lab",
        "medicine",
        "Medicine dose",
        medicine,
        &[(60., 40.), (50., 30.), (75., 50.)],
    ),
    d(
        "lab",
        "chemical",
        "Chemical bottle",
        chemical,
        &[(50., 30.), (60., 40.), (75., 50.)],
    ),
    // School
    d(
        "school",
        "notebook",
        "Notebook",
        student,
        &[(75., 50.), (80., 50.), (100., 50.), (60., 40.)],
    ),
    d(
        "school",
        "name",
        "Name sticker",
        belongs_to,
        &[(40., 15.), (50., 20.), (30., 12.)],
    ),
    d(
        "school",
        "library",
        "Library book",
        library_book,
        &[(50., 30.), (50., 25.), (40., 30.)],
    ),
    d(
        "school",
        "timetable",
        "Timetable",
        timetable,
        &[(100., 50.), (100., 75.), (75., 50.)],
    ),
    // Round
    star(
        "round",
        "thanks",
        "Thank you",
        round_text,
        &[(40., 40.), (50., 50.), (30., 30.), (60., 60.)],
    ),
    d(
        "round",
        "seal",
        "Quality seal",
        round_seal,
        &[(40., 40.), (50., 50.), (30., 30.)],
    ),
    d(
        "round",
        "qr",
        "QR code",
        round_qr,
        &[(40., 40.), (30., 30.), (50., 50.)],
    ),
    d(
        "round",
        "price",
        "Price dot",
        round_price,
        &[(30., 30.), (25., 25.), (40., 40.)],
    ),
    d(
        "round",
        "bottle",
        "Bottle top",
        round_bottle,
        &[(40., 40.), (50., 50.), (60., 60.)],
    ),
    d(
        "round",
        "number",
        "Number dot",
        round_number,
        &[(20., 20.), (25., 25.), (30., 30.), (15., 15.)],
    ),
];

fn size_text(w: f32, h: f32) -> String {
    let n = |v: f32| {
        if v.fract() == 0. {
            format!("{v:.0}")
        } else {
            format!("{v:.1}")
        }
    };
    format!("{}x{}", n(w), n(h))
}

/// Every ready-made template, in catalogue order.
pub fn entries() -> Vec<Entry> {
    let mut out = Vec::new();
    for design in DESIGNS {
        for (i, &(w, h)) in design.sizes.iter().enumerate() {
            let round = design.category == "round";
            out.push(Entry {
                id: format!("{}-{}-{}", design.category, design.slug, size_text(w, h)),
                name: if crate::units::other_currency().is_some() { design.name.replace("MRP declaration", "Product declaration").replace("MRP", "price") } else { design.name.to_string() },
                category: design.category,
                width: w,
                height: h,
                popular: design.popular && i == 0,
                round,
                layout: design.layout,
            });
        }
    }
    out
}

impl Entry {
    /// "50 × 30 mm", or "⌀ 40 mm" for round labels.
    pub fn size_label(&self) -> String {
        let n = |v: f32| {
            if v.fract() == 0. {
                format!("{v:.0}")
            } else {
                format!("{v:.1}")
            }
        };
        if self.round {
            format!("⌀ {} mm", n(self.width))
        } else {
            format!("{} × {} mm", n(self.width), n(self.height))
        }
    }

    /// True when every word of `query` is in the name, category or size.
    pub fn matches(&self, query: &str) -> bool {
        let category = CATEGORIES
            .iter()
            .find(|c| c.id == self.category)
            .map_or("", |c| c.name);
        let hay = format!(
            "{} {} {} {}",
            self.name,
            category,
            self.size_label(),
            size_text(self.width, self.height)
        )
        .to_lowercase();
        query
            .to_lowercase()
            .split_whitespace()
            .all(|w| hay.contains(w))
    }

    /// The label, ready to open in the editor.
    pub fn build(&self) -> Project {
        let mut sheet = Sheet::new(&self.name, self.width, self.height);
        (self.layout)(&mut sheet);
        let mut p = sheet.p;
        if let Some(currency) = crate::units::other_currency() {
            p.elements.iter_mut().for_each(|e| e.content = elsewhere(&e.content, &currency));
        }
        p.tag = CATEGORIES
            .iter()
            .find(|c| c.id == self.category)
            .map_or("", |c| c.name)
            .to_string();
        if self.round {
            p.corner_radius_mm = self.width.min(self.height) / 2.;
        }
        p
    }
}

/// Words of a ready-made label outside India: prices in the person's own currency, and none
/// of the declarations only Indian law asks for.
fn elsewhere(content: &str, currency: &str) -> String {
    let sign = if matches!(currency, "$" | "£" | "¥") { currency.to_string() } else { format!("{currency} ") };
    content
        .lines()
        .filter(|l| !l.starts_with("FSSAI"))
        .map(|l| {
            l.replace("MRP (incl. of all taxes)", "Price")
                .replace("MRP incl. taxes", "Tax included")
                .replace("MRP ₹", "₹")
                .replace("MRP", "Price")
                .replace("Country of origin\tIndia", "Country of origin\t")
                .replace("PIN code", "postcode")
                .replace("₹ ", &sign)
                .replace('₹', &sign)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The template with this id.
pub fn find(id: &str) -> Option<Entry> {
    entries().into_iter().find(|e| e.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Calibration;
    use std::collections::HashSet;

    #[test]
    fn every_template_is_valid_and_prints_at_203_and_300_dpi() {
        let font = crate::render::load_font().unwrap();
        let all = entries();
        assert!(all.len() >= 250, "{} templates", all.len());
        let mut ids = HashSet::new();
        let mut faults = Vec::new();
        for e in &all {
            assert!(ids.insert(e.id.clone()), "duplicate id {}", e.id);
            assert!(CATEGORIES.iter().any(|c| c.id == e.category), "{}", e.id);
            let p = e.build();
            if let Err(err) = p.validate() {
                faults.push(format!("{}: {err}", e.id));
                continue;
            }
            for el in &p.elements {
                if !(el.x >= -0.01
                    && el.y >= -0.5
                    && el.x + el.width <= p.width + 0.01
                    && el.y + el.height <= p.height + 0.5)
                {
                    faults.push(format!(
                        "{}: “{}” lies outside the label ({} {} {} {})",
                        e.id, el.content, el.x, el.y, el.width, el.height
                    ));
                }
            }
            for dpi in [203., 300.] {
                match crate::render::render_row(&p, Calibration::default(), dpi, &font, false, 0) {
                    Ok(img) if img.pixels().any(|px| px[0] < 128) => {}
                    Ok(_) => faults.push(format!("{}: nothing printed", e.id)),
                    Err(err) => faults.push(format!("{} at {dpi} dpi: {err}", e.id)),
                }
            }
        }
        assert!(
            faults.is_empty(),
            "{} faults:
{}",
            faults.len(),
            faults.join(
                "
"
            )
        );
        // Every category has templates, and Popular is a short list.
        for c in CATEGORIES.iter().filter(|c| c.id != "popular") {
            assert!(all.iter().any(|e| e.category == c.id), "{} is empty", c.id);
        }
        let popular = all.iter().filter(|e| e.popular).count();
        assert!((8..=20).contains(&popular), "{popular} popular");
    }

    /// Rows of the text that carry ink.
    fn ink_rows(e: &Element, font: &crate::fonts::LabelFont) -> usize {
        let mut image = crate::render::draw_element(e, &e.content, 300., font).unwrap().image;
        if matches!(e.rotation % 360, 90 | 270) {
            image = image::imageops::rotate90(&image);
        }
        image.rows().filter(|row| row.clone().any(|p| p[3] > 100)).count()
    }

    #[test]
    fn no_letter_of_a_template_is_cut_off() {
        let mut fonts = vec![crate::render::load_font().unwrap()];
        // As wide as the usual letters of a Linux system.
        fonts.extend(crate::fonts::resolve("Verdana", false, false));
        let mut cut = Vec::new();
        for (entry, font) in entries().into_iter().flat_map(|e| fonts.iter().map(move |f| (e.clone(), f))) {
            for e in entry.build().elements {
                if e.kind != Kind::Text || e.style.inverse || e.content.is_empty() {
                    continue;
                }
                let mut roomy = e.clone();
                // Turned text has its lines across the width.
                if matches!(e.rotation % 360, 90 | 270) {
                    roomy.width *= 2.;
                } else {
                    roomy.height *= 2.;
                }
                let (is, should) = (ink_rows(&e, font), ink_rows(&roomy, font));
                // One row may differ: the soft edge falls on other dots after the move.
                if is + 1 < should {
                    cut.push(format!("{}: “{}” {is} of {should} rows", entry.id, e.content));
                }
            }
        }
        assert!(cut.is_empty(), "{} cut:\n{}", cut.len(), cut.join("\n"));
    }

    #[test]
    fn search_and_lookup() {
        let e = find("retail-price-50x30").unwrap();
        assert_eq!(e.size_label(), "50 × 30 mm");
        assert!(e.matches("price 50x30") && e.matches("retail") && !e.matches("cable"));
        assert_eq!(find("round-qr-40x40").unwrap().size_label(), "⌀ 40 mm");
        assert_eq!(
            find("round-qr-40x40").unwrap().build().corner_radius_mm,
            20.
        );
        assert!(find("nope").is_none());
    }

    /// Writes every template as a PNG for a visual check:
    /// `CATALOG_DUMP=<dir> cargo test --lib catalog::tests::dump -- --ignored`.
    #[test]
    #[ignore]
    fn dump() {
        let dir =
            std::path::PathBuf::from(std::env::var("CATALOG_DUMP").expect("set CATALOG_DUMP"));
        std::fs::create_dir_all(&dir).unwrap();
        let font = crate::render::load_font().unwrap();
        for e in entries() {
            let img = crate::render::render_preview_row(
                &e.build(),
                Calibration::default(),
                203.,
                &font,
                false,
                0,
            )
            .unwrap();
            img.save(dir.join(format!("{}.png", e.id))).unwrap();
        }
    }
}
