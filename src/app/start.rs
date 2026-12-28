//! New-label dialog with the template library.
use super::theme::{self, section};
use super::tour;
use eframe::egui::{self, vec2, Color32, CornerRadius, RichText, Sense, Stroke, Vec2};
use crate::library::{Library, Meta};
use std::collections::HashMap;

/// Recent-file entry stored by 0.7.0; read once to seed the template library.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Recent {
    pub path: String,
    pub name: String,
    #[serde(default)]
    pub tag: String,
    pub width: f32,
    pub height: f32,
}

pub enum StartChoice {
    New {
        width: f32,
        height: f32,
        columns: u8,
    },
    Template(String),
    Browse,
    /// One label per row of a spreadsheet.
    Excel,
    /// Numbered labels: 001, 002, 003 with a barcode.
    Serial,
    /// A photo or picture on a label, in black and white.
    Photo,
    /// A page of a PDF, cropped to the label (`shipping`: a marketplace shipping label).
    Pdf {
        shipping: bool,
    },
}

pub struct StartDialog {
    pub open: bool,
    /// The guide's Next: make the custom size shown.
    pub create: bool,
    /// How many labels this window started.
    pub made: u32,
    query: String,
    custom: (f32, f32),
    thumbs: HashMap<String, Option<egui::TextureHandle>>,
}

const SIZES: &[(&str, f32, f32, u8)] = &[
    ("Small tag", 50., 15., 1),
    ("Cable / jewellery", 15., 50., 1),
    ("Price label", 40., 30., 1),
    ("Product label", 50., 30., 1),
    ("Shelf label", 60., 40., 1),
    ("2 × 1 in", 50.8, 25.4, 1),
    ("Shipping 4 × 6 in", 101.6, 152.4, 1),
    ("Shipping 100 × 150", 100., 150., 1),
    ("4-up roll 110 × 15", 110., 15., 4),
];

impl StartDialog {
    pub fn new() -> Self {
        Self {
            open: false,
            create: false,
            made: 0,
            query: String::new(),
            custom: if crate::units::inches() { (50.8, 25.4) } else { (50., 30.) },
            thumbs: HashMap::new(),
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, library: &Library) -> Option<StartChoice> {
        if !self.open {
            return None;
        }
        let pal = theme::palette(ctx);
        let mut choice = None;
        let modal = egui::Modal::new(egui::Id::new("start")).show(ctx, |ui| {
            ui.set_width(900.);
            ui.horizontal(|ui| {
                ui.add(theme::icon_image(ui, "templates", 20., pal.accent));
                ui.heading("New & open");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::icon_button(ui, "x", "Close").clicked() {
                        self.open = false;
                    }
                });
            });
            let mut divider_x = 0.;
            let columns = ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(430.);
                    section(ui, "New label");
                    let sizes = egui::Grid::new("sizes")
                        .spacing(vec2(8., 8.))
                        .show(ui, |ui| {
                            for (n, (name, w, h, cols)) in SIZES.iter().enumerate() {
                                if size_card(ui, name, *w, *h, *cols, pal).clicked() {
                                    choice = Some(StartChoice::New {
                                        width: *w,
                                        height: *h,
                                        columns: *cols,
                                    });
                                }
                                if n % 3 == 2 {
                                    ui.end_row();
                                }
                            }
                        });
                    tour::mark(ui, "tour-size", sizes.response.rect);
                    section(ui, "Custom size");
                    let custom = ui.horizontal(|ui| {
                        ui.add(
                            theme::length_value(&mut self.custom.0, 1.0..=1000.).speed(0.5),
                        );
                        ui.label("×");
                        ui.add(
                            theme::length_value(&mut self.custom.1, 1.0..=1000.).speed(0.5),
                        );
                        if theme::primary_button(ui, Some("plus"), "Create").on_hover_text("Start a blank label of this size").clicked() || std::mem::take(&mut self.create) {
                            choice = Some(StartChoice::New {
                                width: self.custom.0,
                                height: self.custom.1,
                                columns: 1,
                            });
                        }
                        ui.add_space(8.);
                        theme::unit_switch(ui);
                    });
                    tour::mark(ui, "tour-size", custom.response.rect);
                    section(ui, "Quick start");
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(8., 8.);
                        let shops = if crate::units::other_currency().is_none() { "From an Amazon, Flipkart or Meesho PDF" } else { "From the PDF of Amazon or another shop" };
                        for (kind, icon, title, hint) in [
                            (StartChoice::Excel, "table", "Labels from Excel", "One label per row of a sheet (Excel, CSV)"),
                            (StartChoice::Serial, "barcode", "Serial labels", "001, 002, 003 with a barcode"),
                            (StartChoice::Photo, "image", "Photo label", "A picture in black and white, with dither and level"),
                            (StartChoice::Pdf { shipping: false }, "file-down", "PDF page", "Any page, cropped to the label"),
                            (StartChoice::Pdf { shipping: true }, "tag", "Shipping label", shops),
                        ] {
                            let tile = egui::Button::image_and_text(theme::icon_image(ui, icon, 16., pal.accent), RichText::new(title).strong())
                                .fill(pal.raised)
                                .stroke(egui::Stroke::new(1.0_f32, pal.border))
                                .corner_radius(8)
                                .min_size(vec2(136., 34.));
                            if ui.add(tile).on_hover_text(hint).clicked() {
                                choice = Some(kind);
                            }
                        }
                    });
                    ui.add_space(12.);
                    if theme::secondary_button(ui, Some("folder-open"), "Open a file…").on_hover_text("Open .lsp, .wdfx (Weida) or .btw (BarTender); it is added to Templates").clicked()
                    {
                        choice = Some(StartChoice::Browse);
                    }
                    ui.small(
                        RichText::new(
                            "Opens LL Studio (.lsp), Weida (.wdfx) and BarTender (.btw) files.",
                        )
                        .color(pal.muted),
                    );
                });
                let (gap, _) = ui.allocate_exact_size(egui::vec2(25., 1.), egui::Sense::hover());
                divider_x = gap.center().x;
                ui.vertical(|ui| {
                    ui.set_width(430.);
                    section(ui, "Your templates");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.query)
                            .hint_text(theme::hint(ui, "Search by name or tag"))
                            .desired_width(f32::INFINITY),
                    );
                    let q = self.query.to_lowercase();
                    let matches: Vec<Meta> = library
                        .list()
                        .into_iter()
                        .filter(|m| q.is_empty() || m.name.to_lowercase().contains(&q) || m.tag.to_lowercase().contains(&q))
                        .collect();
                    if matches.is_empty() {
                        ui.add_space(20.);
                        ui.label(RichText::new("Labels you open or save are stored here.").color(pal.muted));
                    }
                    egui::ScrollArea::vertical().max_height(470.).show(ui, |ui| {
                        for m in matches {
                            let tex = self
                                .thumbs
                                .entry(format!("{}-{}", m.id, m.revision))
                                .or_insert_with(|| {
                                    image::open(library.thumbnail_path(&m.id)).ok().map(|img| {
                                        let img = img.to_rgba8();
                                        ctx.load_texture(
                                            format!("start-{}-{}", m.id, m.revision),
                                            egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()),
                                            egui::TextureOptions::LINEAR,
                                        )
                                    })
                                })
                                .clone();
                            let resp = egui::Frame::new()
                                .fill(pal.raised)
                                .corner_radius(10)
                                .inner_margin(8)
                                .show(ui, |ui| {
                                    ui.set_width(410.);
                                    ui.horizontal(|ui| {
                                        let (rect, _) = ui.allocate_exact_size(vec2(96., 64.), Sense::hover());
                                        ui.painter().rect_filled(rect, 6., pal.canvas);
                                        if let Some(t) = &tex {
                                            let s = t.size_vec2();
                                            let k = (88. / s.x).min(56. / s.y);
                                            ui.painter().image(
                                                t.id(),
                                                egui::Rect::from_center_size(rect.center(), s * k),
                                                egui::Rect::from_min_max(egui::pos2(0., 0.), egui::pos2(1., 1.)),
                                                Color32::WHITE,
                                            );
                                        }
                                        ui.vertical(|ui| {
                                            ui.add(egui::Label::new(RichText::new(&m.name).strong()).truncate());
                                            ui.horizontal(|ui| {
                                                let kind = match m.format.as_str() {
                                                    "btw" => "BarTender",
                                                    "wdfx" => "Weida",
                                                    "zpl" => "ZPL",
                                                    _ => "LL Studio",
                                                };
                                                theme::chip(ui, kind, pal.accent);
                                                ui.small(RichText::new(crate::units::size(m.width, m.height)).color(pal.muted));
                                                if !m.tag.is_empty() {
                                                    theme::chip(ui, &m.tag, pal.muted);
                                                }
                                            });
                                        });
                                    });
                                })
                                .response
                                .interact(Sense::click());
                            if resp.hovered() {
                                ui.painter().rect_stroke(resp.rect, CornerRadius::same(10), Stroke::new(1.0_f32, pal.accent), egui::StrokeKind::Inside);
                            }
                            if resp.clicked() {
                                choice = Some(StartChoice::Template(m.id.clone()));
                            }
                            ui.add_space(6.);
                        }
                    });
                });
            });
            ui.painter().vline(
                divider_x,
                columns.response.rect.y_range(),
                egui::Stroke::new(1.0_f32, pal.border),
            );
        });
        if modal.should_close() {
            self.open = false;
        }
        if choice.is_some() {
            self.open = false;
        }
        choice
    }
}

fn size_card(
    ui: &mut egui::Ui,
    name: &str,
    w: f32,
    h: f32,
    cols: u8,
    pal: theme::Palette,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(134., 96.), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{name}, {}", crate::units::size(w, h))));
    let lit = response.hovered() || response.has_focus();
    let fill = if lit {
        pal.accent_soft
    } else {
        pal.raised
    };
    ui.painter().rect_filled(rect, 10., fill);
    if lit {
        ui.painter().rect_stroke(
            rect,
            10.,
            Stroke::new(1.0_f32, pal.accent),
            egui::StrokeKind::Inside,
        );
    }
    // Proportional sketch of the label.
    let area = egui::Rect::from_min_size(rect.min + vec2(10., 10.), vec2(rect.width() - 20., 44.));
    let k = (area.width() / w).min(area.height() / h);
    let sketch = egui::Rect::from_center_size(area.center(), Vec2::new(w, h) * k);
    ui.painter().rect_filled(sketch, 3., Color32::WHITE);
    ui.painter().rect_stroke(
        sketch,
        3.,
        Stroke::new(1.0_f32, pal.border),
        egui::StrokeKind::Inside,
    );
    for c in 1..cols {
        let x = sketch.left() + sketch.width() * c as f32 / cols as f32;
        ui.painter().line_segment(
            [egui::pos2(x, sketch.top()), egui::pos2(x, sketch.bottom())],
            Stroke::new(1.0_f32, pal.section_guide),
        );
    }
    ui.painter().text(
        egui::pos2(rect.center().x, rect.bottom() - 28.),
        egui::Align2::CENTER_CENTER,
        name,
        egui::FontId::proportional(12.5),
        pal.text,
    );
    ui.painter().text(
        egui::pos2(rect.center().x, rect.bottom() - 12.),
        egui::Align2::CENTER_CENTER,
        crate::units::size(w, h),
        egui::FontId::proportional(11.),
        pal.muted,
    );
    response
}
