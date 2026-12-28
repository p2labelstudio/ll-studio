//! Right-hand properties panel. Shows the label when nothing is selected, otherwise the
//! selected objects, grouped into short sections.
use super::document::{bounds, transform, AlignTo, Document, Order, Selection};
use super::theme::{self, icon_toggle, row, section};
use super::Action;
use eframe::egui::{self, DragValue, RichText, Vec2};
use crate::model::*;

pub struct Inspector {
    pub focus_content: bool,
    /// The font library window was asked for.
    pub open_fonts: bool,
    pub(super) font_query: String,
    aspect_locked: bool,
    /// The QR content builder's form (Wi-Fi, contact, email…).
    qr_form: crate::qr_content::QrContent,
}

const PT_PER_MM: f32 = 72. / 25.4;

/// How a date can look, each shown as today would print.
const DATES: [&str; 10] = ["%d.%m.%Y", "%d/%m/%Y", "%m/%d/%Y", "%Y-%m-%d", "%d %b %Y", "%b %Y", "%d/%m/%y", "%A", "%H:%M", "%d/%m/%Y %H:%M"];

fn date_formats(ui: &mut egui::Ui, doc: &mut Document, i: usize, now: &str) {
    ui.horizontal_wrapped(|ui| {
        for format in DATES {
            let shown = crate::clock::now().format(format).to_string();
            if ui.selectable_label(now == format, shown).on_hover_text("The date or time of printing, written like this").clicked() {
                doc.edit().elements[i].content = format.into();
            }
        }
    });
}

/// A serial number: where it starts, how it goes on, and what stands around it.
fn serial_section(ui: &mut egui::Ui, doc: &mut Document, i: usize, now: &crate::data::Counter) {
    let pal = theme::palette(ui.ctx());
    let mut c = now.clone();
    const KINDS: [(&str, &str, &str); 6] = [
        ("n", "Numbers: 1, 2, 3", "001"),
        ("d", "Decimals: 0.5, 1.0", "0.5"),
        ("a", "Letters: A … Z, AA", "A"),
        ("m", "Letters and digits: 00A", "00A"),
        ("x", "Hex: 9, A … F, 10", "1"),
        ("c", "Your own characters", "a"),
    ];
    row(ui, "Counts", |ui| {
        let shown = KINDS.iter().find(|(k, ..)| *k == c.kind).map_or("Numbers", |(_, name, _)| name);
        egui::ComboBox::from_id_salt("serial-kind").selected_text(shown).width(ui.available_width()).show_ui(ui, |ui| {
            for (kind, name, first) in KINDS {
                if ui.selectable_label(c.kind == kind, name).clicked() && c.kind != kind {
                    (c.kind, c.first) = (kind.into(), first.into());
                    c.step = if kind == "d" { "0.5" } else { "1" }.into();
                    if kind == "c" && c.chars.chars().count() < 2 {
                        c.chars = "abc".into();
                    }
                }
            }
        });
    });
    let text = |ui: &mut egui::Ui, value: &mut String, most: usize| ui.add(egui::TextEdit::singleline(value).char_limit(most).desired_width(f32::INFINITY));
    row(ui, "Starts at", |ui| text(ui, &mut c.first, 20)).on_hover_text("The first label. 001 keeps three digits");
    row(ui, "Goes up by", |ui| text(ui, &mut c.step, 8)).on_hover_text("-1 counts down");
    if c.kind == "c" {
        row(ui, "Characters", |ui| text(ui, &mut c.chars, 40)).on_hover_text("In the order they count");
        c.chars.retain(|ch| !matches!(ch, ',' | '}' | '{'));
    }
    row(ui, "Before it", |ui| text(ui, &mut c.before, 60));
    row(ui, "After it", |ui| text(ui, &mut c.after, 60));
    row(ui, "Digits", |ui| {
        ui.add(egui::DragValue::new(&mut c.width).range(0..=20).speed(0.1)).on_hover_text("At least this many: 3 turns 7 into 007. 0 leaves the number as it is");
    });
    c.first.retain(|ch| !matches!(ch, ',' | '}' | '{'));
    c.step.retain(|ch| !matches!(ch, ',' | '}' | '{'));
    let next: Vec<String> = (0..3).filter_map(|n| crate::data::resolve_template(&c.content(), None, n).ok()).collect();
    if next.len() == 3 {
        ui.label(RichText::new(format!("{} … Set how many under Print › Labels", next.join(", "))).small().color(pal.muted));
    }
    if c != *now {
        doc.edit().elements[i].content = c.content();
    }
}

fn mm_field(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
) -> egui::Response {
    ui.add_sized([86., 28.], theme::length_value(value, range))
}

impl Inspector {
    pub fn new() -> Self {
        Self {
            focus_content: false,
            open_fonts: false,
            font_query: String::new(),
            aspect_locked: false,
            qr_form: crate::qr_content::QrContent::Url { url: String::new() },
        }
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        doc: &mut Document,
        selection: &mut Selection,
        actions: &mut Vec<Action>,
        font: &crate::fonts::LabelFont,
    ) {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width() - 4.);
                if selection.is_empty() {
                    self.label_panel(ui, doc, actions);
                } else {
                    self.selection_panel(ui, doc, selection, actions, font);
                }
                ui.add_space(24.);
            });
    }

    fn label_panel(&mut self, ui: &mut egui::Ui, doc: &mut Document, actions: &mut Vec<Action>) {
        let pal = theme::palette(ui.ctx());
        ui.horizontal(|ui| {
            ui.add(theme::icon_image(ui, "tag", 18., pal.accent));
            ui.heading("Label");
        });
        let mut name = doc.project.name.clone();
        row(ui, "Name", |ui| {
            if ui
                .add(egui::TextEdit::singleline(&mut name).desired_width(f32::INFINITY))
                .changed()
            {
                doc.edit().name = name.clone();
            }
        });
        let mut tag = doc.project.tag.clone();
        row(ui, "Tag", |ui| {
            if ui
                .add(
                    egui::TextEdit::singleline(&mut tag)
                        .hint_text(theme::hint(ui, "for searching templates"))
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                doc.edit().tag = tag.clone();
            }
        });

        ui.horizontal(|ui| {
            section(ui, "Size");
            ui.add_space(12.);
            theme::unit_switch(ui);
        });
        let (w, h) = (doc.project.width, doc.project.height);
        let current = PRESETS
            .iter()
            .find(|(_, pw, ph)| (pw - w).abs() < 0.05 && (ph - h).abs() < 0.05)
            .map_or("Custom".to_string(), |(n, _, _)| n.to_string());
        row(ui, "Preset", |ui| {
            egui::ComboBox::from_id_salt("preset")
                .selected_text(current)
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for (label, pw, ph) in PRESETS {
                        if ui
                            .selectable_label(false, *label)
                            .on_hover_text("Use this label size")
                            .clicked()
                        {
                            let p = doc.edit();
                            p.width = *pw;
                            p.height = *ph;
                            actions.push(Action::Fit);
                        }
                    }
                });
        });
        let (mut w, mut h) = (w, h);
        row(ui, "Width", |ui| {
            if mm_field(ui, &mut w, 1.0..=1000.).changed() {
                doc.edit().width = w;
            }
        });
        row(ui, "Height", |ui| {
            if mm_field(ui, &mut h, 1.0..=1000.).changed() {
                doc.edit().height = h;
            }
            if theme::icon_button(ui, "rotate-cw", "Swap width and height").clicked() {
                let p = doc.edit();
                std::mem::swap(&mut p.width, &mut p.height);
                actions.push(Action::Fit);
            }
        });
        let mut radius = doc.project.corner_radius_mm;
        row(ui, "Corners", |ui| {
            if mm_field(ui, &mut radius, 0.0..=20.)
                .on_hover_text("Die-cut corner radius (editor only)")
                .changed()
            {
                doc.edit().corner_radius_mm = radius;
            }
        });

        section(ui, "Multi-up");
        let mut grid = doc.project.grid;
        let mut changed = false;
        row(ui, "Across", |ui| {
            changed |= ui
                .add(DragValue::new(&mut grid.columns).range(1..=10))
                .changed();
            ui.label("Down");
            changed |= ui
                .add(DragValue::new(&mut grid.rows).range(1..=10))
                .changed();
        });
        if grid.count() > 1 {
            row(ui, "Gap X", |ui| {
                changed |= mm_field(ui, &mut grid.gap_x, 0.0..=50.).changed()
            });
            row(ui, "Gap Y", |ui| {
                changed |= mm_field(ui, &mut grid.gap_y, 0.0..=50.).changed()
            });
            changed |= theme::checkbox(ui, &mut grid.show_guides, "Show section guides")
                .on_hover_text("Outline each label of a multi-up row in the editor")
                .changed();
            if ui
                .button("Copy first section to all")
                .on_hover_text("Duplicates objects in the first section into every other one")
                .clicked()
            {
                actions.push(Action::CopyFirstSection);
            }
        }
        if changed {
            let mut test = doc.project.clone();
            test.grid = grid;
            if test.validate().is_ok() {
                doc.edit().grid = grid;
            }
        }
        ui.small(RichText::new("Each section prints the next data record.").color(pal.muted));

        section(ui, "Printing defaults");
        let mut darkness = doc.project.print_darkness;
        row(ui, "Darkness", |ui| {
            if ui.add(egui::Slider::new(&mut darkness, 1..=15)).changed() {
                doc.edit().print_darkness = darkness;
            }
        });
        let speed = doc.project.print_speed;
        row(ui, "Speed", |ui| {
            let text = if speed == 0 {
                "Printer default".to_string()
            } else {
                format!("{speed} in/s")
            };
            egui::ComboBox::from_id_salt("speed")
                .selected_text(text)
                .show_ui(ui, |ui| {
                    let mut pick = |ui: &mut egui::Ui, v: u8, label: String| {
                        if ui
                            .selectable_label(speed == v, label)
                            .on_hover_text("Print speed; slower is darker and sharper")
                            .clicked()
                        {
                            doc.edit().print_speed = v;
                        }
                    };
                    pick(ui, 0, "Printer default".into());
                    for v in 1..=8u8 {
                        pick(ui, v, format!("{v} in/s"));
                    }
                });
        });
        let mut gap = doc.project.gap_mm;
        row(ui, "Label gap", |ui| {
            if mm_field(ui, &mut gap, 0.0..=50.)
                .on_hover_text("Gap between labels on the roll")
                .changed()
            {
                doc.edit().gap_mm = gap;
            }
        });
        let (mut ox, mut oy) = (doc.project.offset_x, doc.project.offset_y);
        row(ui, "Offset X", |ui| {
            if mm_field(ui, &mut ox, -50.0..=50.)
                .on_hover_text("Template print offset, added to printer calibration")
                .changed()
            {
                doc.edit().offset_x = ox;
            }
        });
        row(ui, "Offset Y", |ui| {
            if mm_field(ui, &mut oy, -50.0..=50.).changed() {
                doc.edit().offset_y = oy;
            }
        });
        ui.add_space(8.);
        ui.small(
            RichText::new("Tip: choose a tool on the left to add objects, or drop a .btw, .wdfx or data file on the window.")
                .color(pal.muted),
        );
    }

    fn selection_panel(
        &mut self,
        ui: &mut egui::Ui,
        doc: &mut Document,
        selection: &mut Selection,
        actions: &mut Vec<Action>,
        font: &crate::fonts::LabelFont,
    ) {
        let pal = theme::palette(ui.ctx());
        let multiple = selection.len() > 1;
        let first = *selection.first().unwrap();
        let kind = doc.project.elements[first].kind.clone();
        let same_kind = selection
            .iter()
            .all(|i| doc.project.elements[*i].kind == kind);

        // Header: icon, name, quick toggles.
        ui.horizontal(|ui| {
            let icon = super::sidebar::tool_icon(&kind);
            ui.add(theme::icon_image(
                ui,
                if multiple { "layers" } else { icon },
                18.,
                pal.accent,
            ));
            if multiple {
                ui.heading(format!("{} objects", selection.len()));
            } else {
                let mut name = doc.project.elements[first].name.clone();
                let hint = kind.label();
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut name)
                            .hint_text(theme::hint(ui, hint))
                            .desired_width(ui.available_width() - 70.)
                            .font(egui::TextStyle::Heading),
                    )
                    .changed()
                {
                    doc.edit().elements[first].name = name;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::icon_button(ui, "trash", "Delete (Del)").clicked() {
                    actions.push(Action::Delete);
                }
                let locked = selection.iter().all(|i| doc.project.elements[*i].locked);
                if icon_toggle(
                    ui,
                    if locked { "lock" } else { "unlock" },
                    "Lock position (Ctrl+L)",
                    locked,
                )
                .clicked()
                {
                    actions.push(Action::ToggleLock);
                }
            });
        });

        // Position & size of the selection bounds.
        section(ui, "Position & size");
        let Some(b) = bounds(&doc.project, selection) else {
            return;
        };
        let (mut x, mut y, mut w, mut h) = (b.x, b.y, b.width, b.height);
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new("X").color(pal.muted));
            changed |= mm_field(ui, &mut x, -1000.0..=2000.).changed();
            ui.label(RichText::new("Y").color(pal.muted));
            changed |= mm_field(ui, &mut y, -1000.0..=2000.).changed();
        });
        let mut resized = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new("W").color(pal.muted));
            resized |= mm_field(ui, &mut w, 0.2..=2000.).changed();
            ui.label(RichText::new("H").color(pal.muted));
            let hr = mm_field(ui, &mut h, 0.2..=2000.);
            if self.aspect_locked && resized {
                h = w * b.height / b.width.max(0.01);
            } else if self.aspect_locked && hr.changed() {
                w = h * b.width / b.height.max(0.01);
            }
            resized |= hr.changed();
            if icon_toggle(ui, "lock", "Keep proportions", self.aspect_locked).clicked() {
                self.aspect_locked = !self.aspect_locked;
            }
        });
        if (changed || resized) && !selection.iter().any(|i| doc.project.elements[*i].locked) {
            let originals: Vec<(usize, Element)> = selection
                .iter()
                .map(|i| (*i, doc.project.elements[*i].clone()))
                .collect();
            transform(
                doc.edit(),
                &originals,
                b,
                GridCell {
                    x,
                    y,
                    width: w,
                    height: h,
                },
            );
        }
        ui.horizontal(|ui| {
            for (icon, tip, how) in [
                ("align-left", "Align left", AlignTo::Left),
                (
                    "align-hcenter",
                    "Align centres horizontally",
                    AlignTo::HCenter,
                ),
                ("align-right", "Align right", AlignTo::Right),
                ("align-top", "Align top", AlignTo::Top),
                (
                    "align-vcenter",
                    "Align centres vertically",
                    AlignTo::VCenter,
                ),
                ("align-bottom", "Align bottom", AlignTo::Bottom),
            ] {
                let tip = if multiple {
                    tip.to_string()
                } else {
                    format!("{tip} on the label")
                };
                if theme::icon_button(ui, icon, &tip).clicked() {
                    actions.push(Action::Align(how));
                }
            }
        });
        ui.horizontal(|ui| {
            if theme::icon_toggle_enabled(
                ui,
                selection.len() > 2,
                "distribute-h",
                "Distribute horizontally",
                false,
            )
            .clicked()
            {
                actions.push(Action::Distribute(true));
            }
            if theme::icon_toggle_enabled(
                ui,
                selection.len() > 2,
                "distribute-v",
                "Distribute vertically",
                false,
            )
            .clicked()
            {
                actions.push(Action::Distribute(false));
            }
            ui.separator();
            if theme::icon_button(ui, "rotate-ccw", "Rotate 90° left").clicked() {
                actions.push(Action::Rotate(false));
            }
            if theme::icon_button(ui, "rotate-cw", "Rotate 90° right (Ctrl+R)").clicked() {
                actions.push(Action::Rotate(true));
            }
            ui.separator();
            if theme::icon_button(ui, "bring-front", "Bring to front").clicked() {
                actions.push(Action::Order(Order::Front));
            }
            if theme::icon_button(ui, "send-back", "Send to back").clicked() {
                actions.push(Action::Order(Order::Back));
            }
        });
        ui.horizontal(|ui| {
            if multiple
                && theme::secondary_button(ui, Some("group"), "Group")
                    .on_hover_text("Move and select these objects together (Ctrl+G)")
                    .clicked()
            {
                actions.push(Action::Group);
            }
            if selection
                .iter()
                .any(|i| doc.project.elements[*i].group.is_some())
                && theme::secondary_button(ui, Some("ungroup"), "Ungroup")
                    .on_hover_text("Separate the group (Ctrl+Shift+G)")
                    .clicked()
            {
                actions.push(Action::Ungroup);
            }
        });

        if !multiple {
            self.content_section(ui, doc, first, font);
        }
        if same_kind {
            self.kind_sections(ui, doc, selection, &kind);
        }

        section(ui, "Output");
        let printable = selection.iter().all(|i| doc.project.elements[*i].printable);
        let visible = selection.iter().all(|i| doc.project.elements[*i].visible);
        let (mut p, mut v) = (printable, visible);
        if theme::checkbox(ui, &mut p, "Print this object")
            .on_hover_text("Unticked objects show in the editor only")
            .changed()
        {
            let proj = doc.edit();
            for i in selection.iter() {
                proj.elements[*i].printable = p;
            }
        }
        if theme::checkbox(ui, &mut v, "Visible")
            .on_hover_text("Hidden objects neither show nor print")
            .changed()
        {
            let proj = doc.edit();
            for i in selection.iter() {
                proj.elements[*i].visible = v;
            }
        }
    }

    /// Black-and-white conversion of an image for thermal printing.
    fn image_look(&mut self, ui: &mut egui::Ui, doc: &mut Document, i: usize, current: ImageLook) {
        section(ui, "Black and white");
        let mut look = current;
        ui.horizontal(|ui| {
            for (mode, label, tip) in [
                (
                    ImageMode::Original,
                    "Original",
                    "Print as drawn; the printer rounds greys itself",
                ),
                (
                    ImageMode::Threshold,
                    "Black & white",
                    "Black where darker than the level: best for logos, text and line art",
                ),
                (
                    ImageMode::Dither,
                    "Dither",
                    "Dots that keep the shades: best for photos",
                ),
                (
                    ImageMode::Dots,
                    "Dots",
                    "A regular dot pattern: best for gradients and grey fills",
                ),
            ] {
                if ui
                    .selectable_label(look.mode == mode, label)
                    .on_hover_text(tip)
                    .clicked()
                {
                    look.mode = mode;
                }
            }
        });
        if look.mode != ImageMode::Original {
            row(ui, "Level", |ui| {
                ui.add(egui::Slider::new(&mut look.level, 1..=254))
                    .on_hover_text("Higher prints more black")
            });
            row(ui, "Brightness", |ui| {
                ui.add(egui::Slider::new(&mut look.brightness, -100..=100))
                    .on_hover_text("Lighter or darker before converting")
            });
            row(ui, "Contrast", |ui| {
                ui.add(egui::Slider::new(&mut look.contrast, -100..=100))
                    .on_hover_text("Separate light and dark more strongly")
            });
            ui.horizontal(|ui| {
                theme::checkbox(ui, &mut look.invert, "Invert")
                    .on_hover_text("Swap black and white");
                if ui
                    .small_button("Reset")
                    .on_hover_text("Level 128, no brightness or contrast change")
                    .clicked()
                {
                    look = ImageLook {
                        mode: look.mode,
                        ..ImageLook::default()
                    };
                }
            });
        }
        if look != current {
            doc.edit().elements[i].image_look = look;
        }
    }

    fn content_section(&mut self, ui: &mut egui::Ui, doc: &mut Document, i: usize, font: &crate::fonts::LabelFont) {
        let pal = theme::palette(ui.ctx());
        let e = doc.project.elements[i].clone();
        match e.kind {
            Kind::Rectangle | Kind::Line => return,
            _ => {}
        }
        section(
            ui,
            match e.kind {
                Kind::Image | Kind::Logo => "Image",
                Kind::Time => "Date or time of printing",
                Kind::Table => "Cells (Tab between columns)",
                _ => "Content",
            },
        );
        if matches!(e.kind, Kind::Image | Kind::Logo) {
            let name = std::path::Path::new(&e.content)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| e.content.clone());
            ui.horizontal(|ui| {
                ui.label(if name.is_empty() {
                    "No image".to_string()
                } else {
                    name
                });
                if e.image.is_some() {
                    theme::chip(ui, "embedded", pal.success);
                }
            });
            if theme::secondary_button(ui, Some("folder-open"), "Choose image…")
                .on_hover_text("Embed a PNG, JPEG, BMP or GIF in the label")
                .clicked()
            {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Images", &["png", "jpg", "jpeg", "bmp", "gif", "webp"])
                    .pick_file()
                {
                    if let Ok(bytes) = std::fs::read(&path) {
                        if let Ok(img) = image::load_from_memory(&bytes) {
                            let content = path.to_string_lossy().into_owned();
                            let el = &mut doc.edit().elements[i];
                            el.image = Some(EmbeddedImage {
                                source: content.clone(),
                                bytes,
                            });
                            el.content = content;
                            // Keep the picture's proportions and suggest a printable look.
                            if img.width() > 0 {
                                el.height = el.width * img.height() as f32 / img.width() as f32;
                            }
                            el.image_look = ImageLook::suggest(&img);
                        }
                    }
                }
            }
            self.image_look(ui, doc, i, e.image_look);
            return;
        }
        let mut content = e.content.clone();
        let multiline = matches!(e.kind, Kind::Text | Kind::Table);
        // A date and a serial number have controls; the code behind them is there for who wants it.
        let counter = crate::data::Counter::find(&content).filter(|_| e.kind != Kind::Time && e.kind != Kind::Table);
        if e.kind == Kind::Time {
            date_formats(ui, doc, i, &content);
        } else if let Some(counter) = &counter {
            serial_section(ui, doc, i, counter);
        }
        if e.kind == Kind::Time || counter.is_some() {
            egui::CollapsingHeader::new(RichText::new(if e.kind == Kind::Time { "Another format" } else { "As text with its code" }).small().color(pal.muted)).id_salt("raw").show(ui, |ui| {
                if ui.add(egui::TextEdit::singleline(&mut content).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace)).changed() {
                    doc.edit().elements[i].content = content.clone();
                }
                ui.label(RichText::new(if e.kind == Kind::Time { "%d day, %m month, %Y year, %b month name, %A weekday, %H:%M time" } else { "{{count:kind,start,step,digits}}" }).small().color(pal.muted));
            });
            self.focus_content = false;
            if e.kind == Kind::Time {
                return;
            }
        } else {
        let editor = if multiline {
            egui::TextEdit::multiline(&mut content).desired_rows(3)
        } else {
            egui::TextEdit::singleline(&mut content)
        }
        .desired_width(f32::INFINITY)
        .font(egui::TextStyle::Monospace);
        let r = ui.add(editor);
        super::tour::mark(ui, "tour-content", r.rect);
        if self.focus_content {
            r.request_focus();
            // The words a new text starts with are ready to be typed over.
            if content == "Text" {
                use egui::text::{CCursor, CCursorRange};
                let mut state = egui::TextEdit::load_state(ui.ctx(), r.id).unwrap_or_default();
                state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(content.chars().count()))));
                state.store(ui.ctx(), r.id);
            }
            self.focus_content = false;
        }
        if r.changed() {
            doc.edit().elements[i].content = content.clone();
        }
        }
        // Data fields.
        let headers: Vec<String> = doc
            .project
            .data
            .as_ref()
            .map(|d| d.headers.clone())
            .unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4., 4.);
            ui.small(RichText::new("Insert").color(pal.muted));
            let mut insert = |ui: &mut egui::Ui, label: &str, token: String, tip: &str| {
                if ui
                    .small_button(label)
                    .on_hover_text(tip)
                    .clicked()
                {
                    let el = &mut doc.edit().elements[i];
                    // Codes usually hold exactly one value: replace a sample value or field.
                    let replace = el.content.is_empty()
                        || (!multiline
                            && (headers_are_whole(&el.content) || !el.content.contains("{{")));
                    if replace {
                        el.content = token;
                    } else {
                        el.content.push_str(&token);
                    }
                }
            };
            for h in &headers {
                insert(ui, h, format!("{{{{{h}}}}}"), "This column of your data: another value on each label");
            }
            insert(ui, "Label #", "{{#}}".into(), "The number of the label: 1, 2, 3…");
            if counter.is_none() {
                insert(ui, "Serial", "{{count:n,001}}".into(), "A number that counts up: 001, 002, 003… Set its start, step and digits here");
            }
            let day = if crate::units::inches() { "%m/%d/%Y" } else { "%d.%m.%Y" };
            insert(ui, "Today", format!("{{{{date:{day}}}}}"), "The day the label is printed");
            insert(ui, "Expiry +30d", format!("{{{{date+30d:{day}}}}}"), "30 days after printing. Change 30d to 6m for months or 1y for a year");
            insert(ui, "Ask at print", "{{ask:Batch}}".into(), "Typed when you print, the same on every label. Change “Batch” to the question");
        });
        if let Err(err) =
            crate::data::resolve_template(&e.content, doc.project.data.as_deref(), 0)
        {
            ui.colored_label(pal.warning, err);
        } else if let Some(letters) = crate::render::resolved_content(&doc.project, &e, 0).ok().flatten().and_then(|text| crate::render::letters_problem(&e, &text, font)) {
            ui.colored_label(pal.warning, letters);
        }
    }

    fn kind_sections(
        &mut self,
        ui: &mut egui::Ui,
        doc: &mut Document,
        selection: &Selection,
        kind: &Kind,
    ) {
        let first = *selection.first().unwrap();
        let e = doc.project.elements[first].clone();
        let text_like = kind.is_text()
            || *kind == Kind::Table
            || (*kind == Kind::Barcode && e.human_readable)
            || (*kind == Kind::Qr && e.human_readable);
        if text_like {
            section(
                ui,
                if matches!(kind, Kind::Qr | Kind::Barcode) {
                    "Readable text"
                } else {
                    "Text"
                },
            );
            self.font_picker(ui, doc, selection, &e);
            let mut pt = e.font_mm * PT_PER_MM;
            ui.horizontal(|ui| {
                if ui
                    .add_sized(
                        [86., 24.],
                        DragValue::new(&mut pt)
                            .range(2.0..=400.)
                            .speed(0.25)
                            .max_decimals(1)
                            .suffix(" pt"),
                    )
                    .changed()
                {
                    for_each(doc, selection, |el| el.font_mm = pt / PT_PER_MM);
                }
                if icon_toggle(ui, "bold", "Bold", e.style.bold).clicked() {
                    let v = !e.style.bold;
                    for_each(doc, selection, |el| el.style.bold = v);
                }
                if icon_toggle(ui, "italic", "Italic", e.style.italic).clicked() {
                    let v = !e.style.italic;
                    for_each(doc, selection, |el| el.style.italic = v);
                }
            });
            if kind.is_text() || *kind == Kind::Table {
                ui.horizontal(|ui| {
                    for (icon, tip, a) in [
                        ("text-left", "Left", Align::Left),
                        ("text-center", "Centre", Align::Center),
                        ("text-right", "Right", Align::Right),
                    ] {
                        if icon_toggle(ui, icon, tip, e.style.align == a).clicked() {
                            for_each(doc, selection, |el| el.style.align = a);
                        }
                    }
                    ui.separator();
                    if icon_toggle(ui, "wrap", "Wrap words to the box width", e.style.wrap)
                        .clicked()
                    {
                        let v = !e.style.wrap;
                        for_each(doc, selection, |el| el.style.wrap = v);
                    }
                });
                let mut fit = e.style.fit;
                if theme::checkbox(ui, &mut fit, "Shrink long lines to fit")
                    .on_hover_text("Narrow the text instead of letting it overflow the box")
                    .changed()
                {
                    for_each(doc, selection, |el| el.style.fit = fit);
                }
            }
            let mut width = e.style.width_scale * 100.;
            row(ui, "Width", |ui| {
                if ui
                    .add(
                        egui::Slider::new(&mut width, 50.0..=150.)
                            .suffix(" %")
                            .max_decimals(0),
                    )
                    .on_hover_text("Horizontal character width")
                    .changed()
                {
                    for_each(doc, selection, |el| el.style.width_scale = width / 100.);
                }
            });
            if !matches!(kind, Kind::Qr | Kind::Barcode)
                && selection.len() == 1
                && ui.small_button("Fit box to text").clicked()
            {
                let font = crate::render::load_font();
                if let Ok(font) = font {
                    let el = &e;
                    let (w, h) = crate::render::measure_text(
                        &el.content,
                        &el.style,
                        el.font_mm,
                        el.style.wrap.then_some(el.width),
                        &font,
                    );
                    let target = &mut doc.edit().elements[first];
                    target.width = w.max(1.);
                    target.height = h.max(1.);
                }
            }
        }
        match kind {
            Kind::Barcode => {
                section(ui, "Barcode");
                row(ui, "Type", |ui| {
                    egui::ComboBox::from_id_salt("symbology")
                        .selected_text(e.barcode_format.label())
                        .width(ui.available_width())
                        .show_ui(ui, |ui| {
                            for f in BarcodeFormat::ALL {
                                if ui
                                    .selectable_label(*f == e.barcode_format, f.label())
                                    .on_hover_text("Barcode symbology")
                                    .clicked()
                                {
                                    let f = f.clone();
                                    for_each(doc, selection, |el| el.barcode_format = f.clone());
                                }
                            }
                        });
                });
                if !e.barcode_format.is_2d() {
                    let mut hr = e.human_readable;
                    if theme::checkbox(ui, &mut hr, "Show readable text").changed() {
                        for_each(doc, selection, |el| el.human_readable = hr);
                    }
                    if let Some(modules) =
                        crate::render::barcode_modules(&e.barcode_format, &e.content)
                    {
                        let module = e.width / modules as f32;
                        // Linear symbols need about ten modules of clear space each side.
                        let quiet = module * 10.;
                        let (page_w, _) = (doc.project.width, doc.project.height);
                        if e.x < quiet || e.x + e.width + quiet > page_w {
                            ui.colored_label(
                                theme::palette(ui.ctx()).warning,
                                format!("Keep {quiet:.1} mm clear on both sides so scanners find the code"),
                            );
                        }
                        ui.small(
                            RichText::new(format!("{modules} modules · {module:.3} mm per module ({:.1} dots at 203 dpi)", module / 25.4 * 203.))
                                .color(theme::palette(ui.ctx()).muted),
                        );
                        ui.horizontal(|ui| {
                            for (label, m) in [
                                ("0.19 mm", 0.1875),
                                ("0.25 mm", 0.25),
                                ("0.33 mm", 0.33),
                                ("0.5 mm", 0.5),
                            ] {
                                if ui
                                    .small_button(label)
                                    .on_hover_text("Set module width")
                                    .clicked()
                                {
                                    let w = modules as f32 * m;
                                    for_each(doc, selection, |el| el.width = w);
                                }
                            }
                        });
                    }
                }
                if e.barcode_format.is_gs1() {
                    ui.label(
                        RichText::new("Type the elements with their AIs in brackets, for example (01)09501101530003(17)261231(10)ABC12. Check digits and dates are checked.")
                            .small()
                            .color(theme::palette(ui.ctx()).muted),
                    );
                }
                if let Err(err) =
                    crate::render::barcode_matrix(&e.barcode_format, &e.content)
                {
                    if !e.content.contains("{{") {
                        ui.colored_label(theme::palette(ui.ctx()).danger, err);
                    }
                }
            }
            Kind::Qr => {
                section(ui, "QR code");
                if let Some(text) = self.qr_builder(ui) {
                    for_each(doc, selection, |el| el.content = text.clone());
                }
                row(ui, "Recovery", |ui| {
                    for ecc in QrEcc::ALL {
                        let label = match ecc {
                            QrEcc::L => "L 7%",
                            QrEcc::M => "M 15%",
                            QrEcc::Q => "Q 25%",
                            QrEcc::H => "H 30%",
                        };
                        if ui
                            .selectable_label(*ecc == e.qr_ecc, label)
                            .on_hover_text("How much of the code can be damaged and still scan")
                            .clicked()
                        {
                            let v = ecc.clone();
                            for_each(doc, selection, |el| el.qr_ecc = v.clone());
                        }
                    }
                });
                let mut version = e.qr_version;
                row(ui, "Version", |ui| {
                    let text = if version == 0 {
                        "Auto".to_string()
                    } else {
                        version.to_string()
                    };
                    if ui
                        .add(
                            DragValue::new(&mut version)
                                .range(0..=40)
                                .custom_formatter(move |_, _| text.clone()),
                        )
                        .changed()
                    {
                        for_each(doc, selection, |el| el.qr_version = version);
                    }
                });
                let mut margin = e.qr_margin;
                row(ui, "Quiet zone", |ui| {
                    if ui
                        .add(DragValue::new(&mut margin).range(0..=10).suffix(" modules"))
                        .changed()
                    {
                        for_each(doc, selection, |el| el.qr_margin = margin);
                    }
                });
                let mut hr = e.human_readable;
                if theme::checkbox(ui, &mut hr, "Show readable text").changed() {
                    for_each(doc, selection, |el| el.human_readable = hr);
                }
            }
            Kind::Rectangle => {
                if let ShapeKind::Border(current) = e.shape {
                    section(ui, "Border");
                    row(ui, "Style", |ui| {
                        egui::ComboBox::from_id_salt("border-style")
                            .selected_text(current.name())
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                for group in crate::borders::CATEGORIES {
                                    ui.label(egui::RichText::new(*group).small().weak());
                                    for s in crate::borders::BorderStyle::ALL
                                        .iter()
                                        .filter(|s| s.category() == *group)
                                    {
                                        if ui.selectable_label(*s == current, s.name()).clicked() {
                                            let v = ShapeKind::Border(*s);
                                            for_each(doc, selection, |el| el.shape = v);
                                        }
                                    }
                                }
                            });
                    });
                    stroke_row(ui, doc, selection, &e);
                    return;
                }
                section(ui, "Shape");
                row(ui, "Shape", |ui| {
                    egui::ComboBox::from_id_salt("shape")
                        .selected_text(e.shape.label())
                        .width(ui.available_width())
                        .show_ui(ui, |ui| {
                            for s in ShapeKind::ALL {
                                if ui
                                    .selectable_label(*s == e.shape, s.label())
                                    .on_hover_text("Shape outline")
                                    .clicked()
                                {
                                    let v = *s;
                                    for_each(doc, selection, |el| el.shape = v);
                                }
                            }
                        });
                });
                stroke_row(ui, doc, selection, &e);
                let mut fill = e.fill;
                if theme::checkbox(ui, &mut fill, "Filled")
                    .on_hover_text("Fill the shape with black")
                    .changed()
                {
                    for_each(doc, selection, |el| el.fill = fill);
                }
            }
            Kind::Line | Kind::Table => {
                section(
                    ui,
                    if *kind == Kind::Line {
                        "Line"
                    } else {
                        "Borders"
                    },
                );
                stroke_row(ui, doc, selection, &e);
            }
            Kind::ArcText => {
                section(ui, "Arc");
                let mut deg = e.arc_degrees;
                row(ui, "Sweep", |ui| {
                    if ui
                        .add(egui::Slider::new(&mut deg, 20.0..=300.).suffix("°"))
                        .changed()
                    {
                        for_each(doc, selection, |el| el.arc_degrees = deg);
                    }
                });
            }
            _ => {}
        }
    }

    fn font_picker(
        &mut self,
        ui: &mut egui::Ui,
        doc: &mut Document,
        selection: &Selection,
        e: &Element,
    ) {
        let family = if e.style.family.is_empty() {
            "Default (Segoe UI)".to_string()
        } else {
            e.style.family.clone()
        };
        let installed =
            e.style.family.is_empty() || crate::fonts::is_installed(&e.style.family);
        let response = egui::ComboBox::from_id_salt("font-family")
            .selected_text(if installed {
                family.clone()
            } else {
                format!("{family} (printer font)")
            })
            .width(ui.available_width())
            .height(360.)
            // A click in the search field must not close the list; choosing a font does.
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show_ui(ui, |ui| {
                let mut chosen = false;
                ui.add(
                    egui::TextEdit::singleline(&mut self.font_query)
                        .hint_text(theme::hint(ui, "Search fonts"))
                        .desired_width(f32::INFINITY),
                );
                if ui
                    .button("Get more fonts…")
                    .on_hover_text("Open the font library")
                    .clicked()
                {
                    self.open_fonts = true;
                    chosen = true;
                }
                let query = self.font_query.to_lowercase();
                if ui
                    .selectable_label(e.style.family.is_empty(), "Default (Segoe UI)")
                    .on_hover_text("Use the app's default font")
                    .clicked()
                {
                    for_each(doc, selection, |el| el.style.family.clear());
                    chosen = true;
                }
                for name in crate::fonts::families() {
                    if !query.is_empty() && !name.to_lowercase().contains(&query) {
                        continue;
                    }
                    if ui
                        .selectable_label(name == e.style.family, &name)
                        .on_hover_text("Use this installed font")
                        .clicked()
                    {
                        for_each(doc, selection, |el| el.style.family = name.clone());
                        chosen = true;
                    }
                }
                if chosen {
                    self.font_query.clear();
                    ui.memory_mut(|m| m.close_popup());
                }
            });
        if !installed {
            response
                .response
                .on_hover_text("Printer-resident font; drawn with a similar installed face");
        }
    }
}

fn stroke_row(ui: &mut egui::Ui, doc: &mut Document, selection: &Selection, e: &Element) {
    let mut stroke = e.stroke_mm;
    row(ui, "Thickness", |ui| {
        if mm_field(ui, &mut stroke, 0.05..=10.).changed() {
            for_each(doc, selection, |el| el.stroke_mm = stroke);
        }
    });
}

fn headers_are_whole(content: &str) -> bool {
    content.starts_with("{{") && content.ends_with("}}") && content.matches("{{").count() == 1
}

fn for_each(doc: &mut Document, selection: &Selection, mut f: impl FnMut(&mut Element)) {
    let p = doc.edit();
    for i in selection {
        if let Some(e) = p.elements.get_mut(*i) {
            f(e);
        }
    }
}

impl Inspector {
    /// "What it does when scanned": builds a web address, Wi-Fi, contact, email, text, call or
    /// map location for the QR code. Returns the content when "Use" is clicked.
    fn qr_builder(&mut self, ui: &mut egui::Ui) -> Option<String> {
        use crate::qr_content::QrContent as Q;
        let mut out = None;
        egui::CollapsingHeader::new("Build the content (Wi-Fi, contact, link…)").id_salt("qr-builder").show(ui, |ui| {
            let kinds: [(&str, Q); 7] = [
                ("Web address", Q::Url { url: String::new() }),
                ("Wi-Fi network", Q::Wifi { ssid: String::new(), password: String::new(), security: "WPA".into(), hidden: false }),
                ("Contact card", Q::Contact { name: String::new(), company: String::new(), phone: String::new(), email: String::new(), website: String::new(), address: String::new() }),
                ("Email", Q::Email { to: String::new(), subject: String::new(), body: String::new() }),
                ("Text message", Q::Sms { number: String::new(), message: String::new() }),
                ("Phone call", Q::Phone { number: String::new() }),
                ("Map location", Q::Location { latitude: 0., longitude: 0. }),
            ];
            let current = kinds.iter().position(|(_, k)| std::mem::discriminant(k) == std::mem::discriminant(&self.qr_form)).unwrap_or(0);
            egui::ComboBox::from_id_salt("qr-kind").selected_text(kinds[current].0).show_ui(ui, |ui| {
                for (i, (label, k)) in kinds.iter().enumerate() {
                    if ui.selectable_label(i == current, *label).clicked() && i != current {
                        self.qr_form = k.clone();
                    }
                }
            });
            let field = |ui: &mut egui::Ui, label: &str, v: &mut String| {
                ui.add(egui::TextEdit::singleline(v).hint_text(theme::hint(ui, label)).desired_width(f32::INFINITY));
            };
            match &mut self.qr_form {
                Q::Url { url } => field(ui, "https://…", url),
                Q::Wifi { ssid, password, security, hidden } => {
                    field(ui, "Network name", ssid);
                    field(ui, "Password", password);
                    ui.horizontal(|ui| {
                        for s in ["WPA", "WEP", "None"] {
                            ui.selectable_value(security, s.to_string(), s);
                        }
                        theme::checkbox(ui, hidden, "Hidden");
                    });
                }
                Q::Contact { name, company, phone, email, website, address } => {
                    field(ui, "Name", name);
                    field(ui, "Company", company);
                    field(ui, "Phone", phone);
                    field(ui, "Email", email);
                    field(ui, "Website", website);
                    field(ui, "Address", address);
                }
                Q::Email { to, subject, body } => {
                    field(ui, "To", to);
                    field(ui, "Subject", subject);
                    field(ui, "Message", body);
                }
                Q::Sms { number, message } => {
                    field(ui, "Phone number", number);
                    field(ui, "Message", message);
                }
                Q::Phone { number } => field(ui, "Phone number", number),
                Q::Location { latitude, longitude } => {
                    ui.horizontal(|ui| {
                        ui.label("Lat");
                        ui.add(DragValue::new(latitude).range(-90.0..=90.0).speed(0.001).max_decimals(6));
                        ui.label("Long");
                        ui.add(DragValue::new(longitude).range(-180.0..=180.0).speed(0.001).max_decimals(6));
                    });
                }
            }
            match self.qr_form.text() {
                Ok(text) => {
                    if ui.button("Use for this code").on_hover_text(text.clone()).clicked() {
                        out = Some(text);
                    }
                }
                Err(why) => {
                    ui.label(RichText::new(why).small().color(theme::palette(ui.ctx()).muted));
                }
            }
        });
        out
    }
}
