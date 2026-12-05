//! A PDF page on a label: pick the page, the part to print (a marketplace shipping label is
//! found by itself), turn it, choose the label size. Pages are drawn by PDFium, which ships
//! next to the app (`tools/fetch-pdfium.sh`); the blocks are found by the same code as on
//! the phone (`crate::pdf_import`).
use super::theme;
use eframe::egui::{self, pos2, vec2, Color32, Rect, RichText, Sense, Stroke};
use image::{DynamicImage, RgbaImage};
use crate::pdf_import::{self, Area};
use pdfium_render::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// What the window makes: a picture and the label it goes on.
pub struct Created {
    pub name: String,
    pub png: Vec<u8>,
    pub width_mm: f32,
    pub height_mm: f32,
    pub shipping: bool,
}

/// PDFium, loaded once for the whole process (it cannot be loaded twice). Its calls are
/// serialised by pdfium-render (`thread_safe`), so sharing the one instance is sound.
struct Shared(&'static Pdfium);
unsafe impl Send for Shared {}
unsafe impl Sync for Shared {}
static PDFIUM: OnceLock<Result<Shared, String>> = OnceLock::new();

/// PDFium, from next to the app, the repository's vendor folder (development), or the system.
fn pdfium() -> Result<&'static Pdfium, String> {
    PDFIUM
        .get_or_init(|| {
            let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default();
            let platform = if cfg!(windows) { "win-x64/bin" } else if cfg!(target_os = "macos") { "mac-arm64/lib" } else { "linux-x64/lib" };
            // Next to the app; in development (and tests) the repository's vendor folder.
            let mut candidates = vec![exe_dir.clone()];
            candidates.extend(exe_dir.ancestors().take(8).map(|d| d.join("vendor/pdfium").join(platform)));
            for dir in candidates {
                if let Ok(bindings) = Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(&dir)) {
                    return Ok(Shared(Box::leak(Box::new(Pdfium::new(bindings)))));
                }
            }
            Pdfium::bind_to_system_library()
                .map(|b| Shared(Box::leak(Box::new(Pdfium::new(b)))))
                .map_err(|_| "PDF pages need the PDFium library (pdfium.dll) next to LL Studio; reinstall LL Studio to restore it".to_string())
        })
        .as_ref()
        .map(|s| s.0)
        .map_err(Clone::clone)
}

/// Pages in a PDF.
fn page_count(path: &Path) -> Result<usize, String> {
    let doc = pdfium()?
        .load_pdf_from_file(path, None)
        .map_err(|e| format!("This PDF cannot be opened ({e})"))?;
    Ok(doc.pages().len() as usize)
}

/// One page drawn about 2400 pixels tall (sharp enough for barcodes), white behind.
fn draw(path: &Path, index: usize) -> Result<DynamicImage, String> {
    let doc = pdfium()?
        .load_pdf_from_file(path, None)
        .map_err(|e| format!("This PDF cannot be opened ({e})"))?;
    let page = doc.pages().get(index as u16).map_err(|e| e.to_string())?;
    let config = PdfRenderConfig::new()
        .set_target_height(2400)
        .set_maximum_width(2400)
        .render_form_data(true);
    let bitmap = page
        .render_with_config(&config)
        .map_err(|e| e.to_string())?;
    let (w, h) = (bitmap.width() as u32, bitmap.height() as u32);
    let mut rgba =
        RgbaImage::from_raw(w, h, bitmap.as_rgba_bytes()).ok_or("The page could not be drawn")?;
    // Transparent backgrounds print as white.
    for p in rgba.pixels_mut() {
        if p[3] < 255 {
            let a = p[3] as u16;
            for c in 0..3 {
                p[c] = ((p[c] as u16 * a + 255 * (255 - a)) / 255) as u8;
            }
            p[3] = 255;
        }
    }
    Ok(DynamicImage::ImageRgba8(rgba))
}

#[derive(Clone, Copy, PartialEq)]
enum Handle {
    Corner(usize),
    Move,
}

pub struct PdfWindow {
    pub open: bool,
    shipping: bool,
    path: Option<PathBuf>,
    pages: usize,
    page: usize,
    drawn: Option<DynamicImage>,
    texture: Option<egui::TextureHandle>,
    blocks: Vec<Area>,
    crop: Area,
    turn: u8,
    size: (f32, f32),
    drag: Option<Handle>,
    error: Option<String>,
}

impl PdfWindow {
    pub fn new() -> Self {
        Self {
            open: false,
            shipping: false,
            path: None,
            pages: 0,
            page: 0,
            drawn: None,
            texture: None,
            blocks: Vec::new(),
            crop: Area::WHOLE,
            turn: 0,
            size: (100., 150.),
            drag: None,
            error: None,
        }
    }

    /// Asks for a PDF and opens it (`shipping`: find the shipping label on its pages).
    pub fn start(&mut self, ctx: &egui::Context, shipping: bool) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .pick_file()
        else {
            return;
        };
        self.open_pdf(ctx, path, shipping);
    }

    /// Opens a PDF at its first page.
    pub fn open_pdf(&mut self, ctx: &egui::Context, path: PathBuf, shipping: bool) {
        self.shipping = shipping;
        self.error = None;
        match page_count(&path) {
            Ok(n) if n > 0 => {
                (self.path, self.pages, self.page, self.turn, self.open) =
                    (Some(path), n, 0, 0, true);
                self.size = if shipping {
                    (101.6, 152.4)
                } else {
                    (100., 150.)
                };
                self.load(ctx);
            }
            Ok(_) => self.error = Some("This PDF has no pages".into()),
            Err(e) => {
                self.error = Some(e);
                self.open = true;
            }
        }
    }

    fn load(&mut self, ctx: &egui::Context) {
        let Some(path) = self.path.clone() else {
            return;
        };
        match draw(&path, self.page) {
            Ok(img) => {
                let ink = pdf_import::Ink::new(&img);
                self.blocks = ink.blocks();
                // A shipping label is the first block; any other page starts trimmed to its ink.
                self.crop = if self.shipping {
                    self.blocks.first().copied().unwrap_or_else(|| ink.all())
                } else {
                    ink.all()
                };
                let preview = img
                    .resize(900, 1200, image::imageops::FilterType::Triangle)
                    .to_rgba8();
                let size = [preview.width() as usize, preview.height() as usize];
                self.texture = Some(ctx.load_texture(
                    "pdf-page",
                    egui::ColorImage::from_rgba_unmultiplied(size, preview.as_raw()),
                    egui::TextureOptions::LINEAR,
                ));
                self.drawn = Some(img);
                if !self.shipping {
                    self.fit_size();
                }
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
    }

    /// A label in the crop's proportions, 100 mm on its long side.
    fn fit_size(&mut self) {
        let Some(img) = &self.drawn else { return };
        let (mut w, mut h) = (
            self.crop.width() * img.width() as f32,
            self.crop.height() * img.height() as f32,
        );
        if self.turn % 2 == 1 {
            std::mem::swap(&mut w, &mut h);
        }
        let k = 100. / w.max(h).max(1.);
        self.size = ((w * k).clamp(10., 300.), (h * k).clamp(10., 300.));
    }

    pub fn window(&mut self, ctx: &egui::Context) -> Option<Created> {
        if !self.open {
            return None;
        }
        let pal = theme::palette(ctx);
        let mut created = None;
        let mut open = self.open;
        let title = if self.shipping {
            "Shipping label from a PDF"
        } else {
            "PDF page on a label"
        };
        egui::Window::new(title)
            .id(egui::Id::new("pdf-window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(760.)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0., 0.))
            .show(ctx, |ui| {
                if let Some(e) = &self.error {
                    ui.colored_label(pal.danger, e);
                }
                let Some(texture) = self.texture.clone() else { return };
                ui.horizontal_top(|ui| {
                    // The page with the crop: drag its corners, or inside it to move it.
                    let tex = texture.size_vec2();
                    let scale = (560. / tex.y).min(380. / tex.x);
                    let (rect, response) = ui.allocate_exact_size(tex * scale, Sense::click_and_drag());
                    let painter = ui.painter_at(rect);
                    painter.image(texture.id(), rect, Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE);
                    let to_screen = |a: Area| Rect::from_min_max(pos2(rect.left() + a.left * rect.width(), rect.top() + a.top * rect.height()), pos2(rect.left() + a.right * rect.width(), rect.top() + a.bottom * rect.height()));
                    let c = to_screen(self.crop);
                    let shade = Color32::from_black_alpha(90);
                    for r in [
                        Rect::from_min_max(rect.min, pos2(rect.right(), c.top())),
                        Rect::from_min_max(pos2(rect.left(), c.bottom()), rect.max),
                        Rect::from_min_max(pos2(rect.left(), c.top()), pos2(c.left(), c.bottom())),
                        Rect::from_min_max(pos2(c.right(), c.top()), pos2(rect.right(), c.bottom())),
                    ] {
                        painter.rect_filled(r, 0., shade);
                    }
                    painter.rect_stroke(c, 0., Stroke::new(2.0_f32, pal.accent), egui::StrokeKind::Middle);
                    let corners = [c.left_top(), c.right_top(), c.left_bottom(), c.right_bottom()];
                    for p in corners {
                        painter.circle_filled(p, 6., pal.accent);
                    }
                    if response.drag_started() {
                        let at = response.interact_pointer_pos().unwrap_or_default();
                        self.drag = corners.iter().position(|p| p.distance(at) < 14.).map(Handle::Corner).or(c.contains(at).then_some(Handle::Move));
                    }
                    if response.dragged() {
                        let d = response.drag_delta();
                        let (dx, dy) = (d.x / rect.width(), d.y / rect.height());
                        let a = &mut self.crop;
                        let min = 0.03;
                        match self.drag {
                            Some(Handle::Corner(0)) => (a.left, a.top) = ((a.left + dx).clamp(0., a.right - min), (a.top + dy).clamp(0., a.bottom - min)),
                            Some(Handle::Corner(1)) => (a.right, a.top) = ((a.right + dx).clamp(a.left + min, 1.), (a.top + dy).clamp(0., a.bottom - min)),
                            Some(Handle::Corner(2)) => (a.left, a.bottom) = ((a.left + dx).clamp(0., a.right - min), (a.bottom + dy).clamp(a.top + min, 1.)),
                            Some(Handle::Corner(_)) => (a.right, a.bottom) = ((a.right + dx).clamp(a.left + min, 1.), (a.bottom + dy).clamp(a.top + min, 1.)),
                            Some(Handle::Move) => {
                                let dx = dx.clamp(-a.left, 1. - a.right);
                                let dy = dy.clamp(-a.top, 1. - a.bottom);
                                (a.left, a.right, a.top, a.bottom) = (a.left + dx, a.right + dx, a.top + dy, a.bottom + dy);
                            }
                            None => {}
                        }
                    }
                    if response.drag_stopped() {
                        self.drag = None;
                        if !self.shipping {
                            self.fit_size();
                        }
                    }

                    ui.vertical(|ui| {
                        ui.set_width(330.);
                        let name = self.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        ui.label(RichText::new(name).strong());
                        if self.pages > 1 {
                            ui.horizontal(|ui| {
                                if ui.add_enabled(self.page > 0, egui::Button::new("‹")).clicked() {
                                    self.page -= 1;
                                    self.load(ui.ctx());
                                }
                                ui.label(format!("Page {} of {}", self.page + 1, self.pages));
                                if ui.add_enabled(self.page + 1 < self.pages, egui::Button::new("›")).clicked() {
                                    self.page += 1;
                                    self.load(ui.ctx());
                                }
                            });
                        }
                        theme::section(ui, "Part to print");
                        ui.horizontal_wrapped(|ui| {
                            for (i, b) in self.blocks.clone().iter().take(5).enumerate() {
                                let label = if self.shipping && i == 0 { "Shipping label".to_string() } else { format!("Section {}", i + 1) };
                                if ui.selectable_label(self.crop == *b, label).clicked() {
                                    self.crop = *b;
                                    if !self.shipping {
                                        self.fit_size();
                                    }
                                }
                            }
                            if ui.selectable_label(self.crop == Area::WHOLE, "Whole page").clicked() {
                                self.crop = Area::WHOLE;
                                if !self.shipping {
                                    self.fit_size();
                                }
                            }
                        });
                        ui.label(RichText::new("Drag the corners to adjust, or inside the box to move it.").color(pal.muted).small());
                        if self.shipping {
                            ui.label(RichText::new("Use the PDF exactly as downloaded from the seller panel (Amazon, Flipkart, Meesho); a screenshot or re-printed PDF may not crop cleanly.").color(pal.muted).small());
                        }
                        theme::section(ui, "Label");
                        ui.horizontal(|ui| {
                            if theme::secondary_button(ui, Some("rotate-cw"), "Turn").on_hover_text("A quarter turn clockwise").clicked() {
                                self.turn = (self.turn + 1) % 4;
                                std::mem::swap(&mut self.size.0, &mut self.size.1);
                            }
                            ui.label(RichText::new(format!("{}°", self.turn as u32 * 90)).color(pal.muted));
                        });
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut self.size.0).range(10.0..=300.).suffix(" mm").speed(0.5));
                            ui.label("×");
                            ui.add(egui::DragValue::new(&mut self.size.1).range(10.0..=1000.).suffix(" mm").speed(0.5));
                        });
                        ui.horizontal_wrapped(|ui| {
                            for (name, w, h) in [("4 × 6 in", 101.6, 152.4), ("100 × 150", 100., 150.), ("100 × 100", 100., 100.), ("75 × 50", 75., 50.)] {
                                if ui.small_button(name).clicked() {
                                    self.size = if self.turn % 2 == 1 { (h, w) } else { (w, h) };
                                }
                            }
                        });
                        ui.add_space(10.);
                        if theme::primary_button(ui, Some("plus"), "Create label").on_hover_text("Opens it as a label: print it, or adjust black and white in Properties").clicked() {
                            if let Some(img) = &self.drawn {
                                let part = pdf_import::crop(img, self.crop, self.turn);
                                let mut png = Vec::new();
                                if part.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).is_ok() {
                                    let stem = self.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "PDF".into());
                                    let name = if self.pages > 1 { format!("{stem} p{}", self.page + 1) } else { stem };
                                    created = Some(Created { name, png, width_mm: self.size.0, height_mm: self.size.1, shipping: self.shipping });
                                }
                            }
                        }
                        if self.pages > 1 {
                            ui.label(RichText::new("One page at a time: create the label, print it, then come back for the next page.").color(pal.muted).small());
                        }
                    });
                });
            });
        self.open = open && created.is_none();
        created
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Calibration, Element, Kind, Project};

    /// A marketplace-style PDF (shipping label on top, invoice below) drawn by PDFium: the
    /// shipping label is the first block.
    #[test]
    fn a_marketplace_pdf_gives_its_shipping_label_first() {
        let font = crate::render::load_font().unwrap();
        let mut p = Project {
            width: 100.,
            height: 200.,
            elements: Vec::new(),
            ..Default::default()
        };
        // A dense shipping label (address lines and a barcode), then an invoice table.
        let mut lines = Vec::new();
        for (i, t) in [
            "SHIP TO: A. Kumar",
            "12 MG Road, Pune 411001",
            "COD  Rs 499  |  Order 4071-1182",
        ]
        .iter()
        .enumerate()
        {
            let mut e = Element::new(Kind::Text, *t, 5., 8. + i as f32 * 6., 90., 6.);
            e.font_mm = 4.;
            lines.push(e);
        }
        lines.push(Element::new(
            Kind::Barcode,
            "AWB123456789",
            10.,
            27.,
            80.,
            30.,
        ));
        for (i, t) in [
            "TAX INVOICE",
            "Item  Qty  Price",
            "T-shirt  1  499.00",
            "Total  499.00",
        ]
        .iter()
        .enumerate()
        {
            let mut e = Element::new(Kind::Text, *t, 5., 120. + i as f32 * 6., 90., 6.);
            e.font_mm = 4.;
            lines.push(e);
        }
        p.elements = lines;
        let path = std::env::temp_dir().join(format!("ls-marketplace-{}.pdf", std::process::id()));
        crate::pdf_export::export(&path, &p, Calibration::default(), &font, 1, 1).unwrap();
        assert_eq!(page_count(&path).unwrap(), 1);
        let page = draw(&path, 0).unwrap();
        let blocks = pdf_import::Ink::new(&page).blocks();
        assert!(blocks.len() >= 2, "label and invoice: {blocks:?}");
        assert!(blocks[0].bottom < 0.35 && blocks[1].top > 0.5, "{blocks:?}");
        assert!(
            blocks[0].top < 0.06,
            "the address lines belong to the label: {blocks:?}"
        );
        let part = pdf_import::crop(&page, blocks[0], 0);
        assert!(
            part.width() as f32 > part.height() as f32 * 1.2,
            "the shipping block is wide and short"
        );
        let _ = std::fs::remove_file(path);
    }
}
