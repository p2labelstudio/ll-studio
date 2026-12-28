//! Left panel: insert tools and the layers list.
use super::document::{expand_groups, Document, Selection};
use super::theme;
use super::Action;
use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, RichText, Sense, Stroke, Vec2};
use crate::model::{Kind, ShapeKind};

pub fn tool_icon(kind: &Kind) -> &'static str {
    match kind {
        Kind::Text => "type",
        Kind::Barcode => "barcode",
        Kind::Qr => "qr-code",
        Kind::Image | Kind::Logo => "image",
        Kind::Rectangle => "square",
        Kind::Line => "minus",
        Kind::Table => "table",
        Kind::Time => "calendar-days",
        Kind::ArcText => "case-upper",
    }
}

pub const TOOLS: &[(Kind, &str, &str)] = &[
    (Kind::Text, "Text", "Add text (T)"),
    (Kind::Barcode, "Barcode", "Add a barcode (B)"),
    (Kind::Qr, "QR code", "Add a QR code (Q)"),
    (Kind::Image, "Image", "Add an image or logo (I)"),
    (Kind::Rectangle, "Shape", "Add a shape (R)"),
    (Kind::Line, "Line", "Add a line (L)"),
    (Kind::Table, "Table", "Add a table"),
    (Kind::Time, "Date", "Add a date/time stamp (D)"),
    (Kind::ArcText, "Arc text", "Add curved text"),
];

/// Content with its fields in plain words: "{{Product}}" reads "Product", "{{ask:Packer}}"
/// "Packer (asked at print)", "{{date+90d}}" "date + 90 days".
pub fn plain_fields(content: &str) -> String {
    let mut out = String::new();
    let mut rest = content;
    while let Some((before, tail)) = rest.split_once("{{") {
        out += before;
        let Some((field, after)) = tail.split_once("}}") else {
            out += tail;
            return out;
        };
        rest = after;
        let field = field.trim();
        out += &match field {
            "#" => "record number".to_string(),
            f if f.starts_with("ask:") => format!("{} (asked at print)", f[4..].split('=').next().unwrap_or_default().trim()),
            f if f.starts_with("serial:") || f.starts_with("count:") => "counter".to_string(),
            f if crate::data::is_macro(f) => {
                let (name, offset) = f.split_once(':').map_or(f, |(f, _)| f).split_at(4);
                let (sign, amount) = offset.split_at(offset.len().min(1));
                match amount.char_indices().last() {
                    Some((i, unit)) => format!("{name} {sign} {} {}", &amount[..i], match unit { 'd' => "days", 'w' => "weeks", 'm' => "months", _ => "years" }),
                    None => name.to_string(),
                }
            }
            f => f.to_string(),
        };
    }
    out + rest
}

#[cfg(test)]
#[test]
fn fields_read_as_words() {
    for (content, words) in [
        ("{{Product}} {{Price}}", "Product Price"),
        ("By {{ask:Packer=Ann}}", "By Packer (asked at print)"),
        ("{{date+90d:%d.%m.%Y}}", "date + 90 days"),
        ("{{date}} {{time:%H:%M}}", "date time"),
        ("No. {{#}} {{serial:0001}}", "No. record number counter"),
        ("open {{field", "open field"),
    ] {
        assert_eq!(plain_fields(content), words);
    }
}

pub struct Sidebar {
    layer_drag: Option<usize>,
}

impl Sidebar {
    pub fn new() -> Self {
        Self { layer_drag: None }
    }

    pub fn tools(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let pal = theme::palette(ui.ctx());
        ui.add_space(4.);
        let columns = 3;
        egui::Grid::new("tools")
            .spacing(vec2(4., 4.))
            .show(ui, |ui| {
                for (n, (kind, label, tip)) in TOOLS.iter().enumerate() {
                    let size = vec2((ui.available_width() / columns as f32).max(58.) - 4., 54.);
                    let (rect, response) = ui.allocate_exact_size(
                        vec2(62., 54.).max(Vec2::new(size.x.min(76.), 54.)),
                        Sense::click(),
                    );
                    if *kind == Kind::Text {
                        super::tour::mark(ui, "tour-text", rect);
                    }
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, *tip));
                    let hovered = response.hovered() || response.has_focus();
                    if hovered {
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(8), pal.accent_soft);
                    }
                    let color = if hovered { pal.accent } else { pal.text };
                    let icon_rect = egui::Rect::from_center_size(
                        rect.center() - vec2(0., 8.),
                        Vec2::splat(20.),
                    );
                    theme::icon_image(ui, tool_icon(kind), 20., color).paint_at(ui, icon_rect);
                    ui.painter().text(
                        pos2(rect.center().x, rect.bottom() - 10.),
                        egui::Align2::CENTER_CENTER,
                        *label,
                        egui::FontId::proportional(11.5),
                        if hovered { pal.accent } else { pal.muted },
                    );
                    if response.on_hover_text(*tip).clicked() {
                        actions.push(Action::Add(kind.clone(), None));
                    }
                    if (n + 1) % columns == 0 {
                        ui.end_row();
                    }
                }
            });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            for (shape, icon) in [
                (ShapeKind::Ellipse, "circle"),
                (ShapeKind::RoundedRectangle, "square"),
                (ShapeKind::Chevron, "chevron-right"),
            ] {
                if theme::icon_button(ui, icon, &format!("Add {}", shape.label().to_lowercase()))
                    .clicked()
                {
                    actions.push(Action::AddShape(shape));
                }
            }
            // Decorative borders, by group; one goes round each label of the row.
            ui.menu_image_button(theme::icon_image(ui, "frame", 16., pal.text), |ui| {
                ui.set_min_width(180.);
                for group in crate::borders::CATEGORIES {
                    ui.menu_button(*group, |ui| {
                        for style in crate::borders::BorderStyle::ALL
                            .iter()
                            .filter(|s| s.category() == *group)
                        {
                            if ui.button(style.name()).clicked() {
                                actions.push(Action::AddBorder(*style));
                                ui.close_menu();
                            }
                        }
                    });
                }
            })
            .response
            .on_hover_text("Add a border");
        });
    }

    pub fn layers(&mut self, ui: &mut egui::Ui, doc: &mut Document, selection: &mut Selection) {
        let pal = theme::palette(ui.ctx());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("LAYERS")
                    .size(11.)
                    .color(pal.muted)
                    .family(egui::FontFamily::Name("strong".into())),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{}", doc.project.elements.len()))
                        .size(11.)
                        .color(pal.muted),
                );
            });
        });
        let n = doc.project.elements.len();
        if n == 0 {
            ui.label(RichText::new("No objects yet").color(pal.muted));
            return;
        }
        let row_h = 28.;
        let mut drop_target: Option<usize> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(ui, row_h, n, |ui, range| {
                for display in range {
                    let i = n - 1 - display; // topmost first
                    let e = doc.project.elements[i].clone();
                    let (rect, response) = ui.allocate_exact_size(
                        vec2(ui.available_width(), row_h),
                        Sense::click_and_drag(),
                    );
                    let selected = selection.contains(&i);
                    if selected {
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(6), pal.accent_soft);
                    } else if response.hovered() {
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(6), pal.raised);
                    }
                    let mut x = rect.left() + 6.;
                    if e.group.is_some() {
                        ui.painter().line_segment(
                            [pos2(x, rect.top() + 4.), pos2(x, rect.bottom() - 4.)],
                            Stroke::new(2.0_f32, pal.section_guide),
                        );
                        x += 6.;
                    }
                    let icon_rect = egui::Rect::from_center_size(
                        pos2(x + 8., rect.center().y),
                        Vec2::splat(15.),
                    );
                    theme::icon_image(
                        ui,
                        tool_icon(&e.kind),
                        15.,
                        if selected { pal.accent } else { pal.muted },
                    )
                    .paint_at(ui, icon_rect);
                    let title = if !e.name.is_empty() {
                        e.name.clone()
                    } else if e.content.trim().is_empty() {
                        e.kind.label().to_string()
                    } else if e.kind == Kind::Time {
                        crate::clock::now().format(&e.content).to_string()
                    } else {
                        plain_fields(e.content.lines().next().unwrap_or("")).chars().take(40).collect()
                    };
                    response.widget_info(|| {
                        let state = match (e.visible, e.locked) {
                            (true, false) => "",
                            (true, true) => ", locked",
                            (false, false) => ", hidden",
                            (false, true) => ", hidden, locked",
                        };
                        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, format!("{} {title}{state}", e.kind.label()))
                    });
                    if response.has_focus() {
                        ui.painter().rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.5_f32, pal.accent), egui::StrokeKind::Inside);
                    }
                    let text_color = if e.visible { pal.text } else { pal.muted };
                    let text_rect = egui::Rect::from_min_max(
                        pos2(x + 22., rect.top()),
                        pos2(rect.right() - 52., rect.bottom()),
                    );
                    // One line, with dots where it is cut.
                    let mut line = egui::text::LayoutJob::simple_singleline(title, egui::FontId::proportional(13.), text_color);
                    line.wrap = egui::text::TextWrapping::truncate_at_width(text_rect.width());
                    let galley = ui.painter().layout_job(line);
                    ui.painter().with_clip_rect(text_rect).galley(
                        pos2(text_rect.left(), rect.center().y - galley.size().y / 2.),
                        galley,
                        text_color,
                    );
                    // Toggles on the right.
                    let eye = egui::Rect::from_center_size(
                        pos2(rect.right() - 36., rect.center().y),
                        Vec2::splat(22.),
                    );
                    let lock = egui::Rect::from_center_size(
                        pos2(rect.right() - 13., rect.center().y),
                        Vec2::splat(22.),
                    );
                    let eye_r = ui.interact(eye, ui.id().with(("eye", i)), Sense::click());
                    let lock_r = ui.interact(lock, ui.id().with(("lock", i)), Sense::click());
                    let show_toggles = response.hovered()
                        || eye_r.hovered()
                        || lock_r.hovered()
                        || !e.visible
                        || e.locked;
                    if show_toggles {
                        let c = |on: bool, hovered: bool| {
                            if hovered {
                                pal.accent
                            } else if on {
                                pal.text
                            } else {
                                pal.muted
                            }
                        };
                        theme::icon_image(
                            ui,
                            if e.visible { "eye" } else { "eye-off" },
                            14.,
                            c(!e.visible, eye_r.hovered()),
                        )
                        .paint_at(ui, eye.shrink(4.));
                        theme::icon_image(
                            ui,
                            if e.locked { "lock" } else { "unlock" },
                            14.,
                            c(e.locked, lock_r.hovered()),
                        )
                        .paint_at(ui, lock.shrink(4.));
                    }
                    if eye_r.on_hover_text("Show / hide").clicked() {
                        doc.apply(|p| p.elements[i].visible = !p.elements[i].visible);
                    } else if lock_r.on_hover_text("Lock / unlock").clicked() {
                        doc.apply(|p| p.elements[i].locked = !p.elements[i].locked);
                    } else if response.clicked() {
                        let modifiers = ui.input(|i| i.modifiers);
                        if modifiers.ctrl || modifiers.shift {
                            if !selection.remove(&i) {
                                selection.insert(i);
                            }
                        } else {
                            *selection = Selection::from([i]);
                            expand_groups(&doc.project, selection);
                        }
                    }
                    if response.drag_started() {
                        self.layer_drag = Some(i);
                    }
                    if self.layer_drag.is_some() {
                        if let Some(p) = ui.input(|inp| inp.pointer.hover_pos()) {
                            if rect.contains(p) {
                                drop_target = Some(i);
                                let y = if p.y < rect.center().y {
                                    rect.top()
                                } else {
                                    rect.bottom()
                                };
                                ui.painter().line_segment(
                                    [pos2(rect.left(), y), pos2(rect.right(), y)],
                                    Stroke::new(2.0_f32, pal.accent),
                                );
                            }
                        }
                    }
                }
            });
        if let Some(from) = self.layer_drag {
            if !ui.input(|i| i.pointer.any_down()) {
                if let Some(to) = drop_target {
                    if to != from {
                        doc.apply(|p| super::document::move_to(p, from, to));
                        *selection = Selection::from([to]);
                    }
                }
                self.layer_drag = None;
            }
        }
        let _ = Color32::TRANSPARENT;
    }
}
