//! Templates tab: the user's saved labels, the ready-made catalogue.
use super::{cloud::CloudPanel, theme};
use eframe::egui::{self, vec2, Color32, CornerRadius, RichText, Sense, Stroke, Vec2};
use crate::catalog;
use crate::library::{Library, Meta};
use std::collections::HashMap;

pub enum TemplateEvent {
    Open(String),
    AddCurrent,
    /// Start a new label from a ready-made template.
    OpenCatalog(String),
    /// Something changed that the account should hear about.
    Changed,
    Message(String, bool),
    /// Open the plan window (a plan limit was reached).
    Plans,
    /// Choose who in the team may use the label with this name.
    Access(String),
}

/// Keeps the place of a card that is scrolled out of sight without drawing it, so a list of
/// hundreds costs no more than the few cards on screen. Its height is the one it had last,
/// else `usual`. False when the card has to be drawn.
fn out_of_sight(ui: &mut egui::Ui, card: egui::Id, usual: f32) -> bool {
    let height = ui.ctx().data(|d| d.get_temp::<egui::Rect>(card)).map_or(usual, |r| r.height());
    let place = egui::Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), height));
    // One card more on each side is drawn, for the keyboard and screen readers.
    if ui.is_rect_visible(place.expand(height)) {
        return false;
    }
    ui.allocate_space(place.size());
    ui.add_space(8.);
    true
}

#[derive(PartialEq, Clone, Copy)]
enum Source {
    Mine,
    Ready,
}

pub struct TemplatesPanel {
    query: String,
    source: Source,
    thumbs: HashMap<String, (u64, Option<egui::TextureHandle>)>,
    editing: Option<(String, String, String)>,
    confirm_delete: Option<String>,
    starred_only: bool,
    category: &'static str,
    catalog: Vec<catalog::Entry>,
    catalog_thumbs: HashMap<String, egui::TextureHandle>,
}

impl TemplatesPanel {
    pub fn new() -> Self {
        Self {
            query: String::new(),
            source: Source::Mine,
            thumbs: HashMap::new(),
            editing: None,
            confirm_delete: None,
            starred_only: false,
            category: "popular",
            catalog: catalog::entries(),
            catalog_thumbs: HashMap::new(),
        }
    }

    /// Ready-made templates: subjects, search and a card each.
    fn ready(
        &mut self,
        ui: &mut egui::Ui,
        font: &crate::fonts::LabelFont,
        events: &mut Vec<TemplateEvent>,
    ) {
        let pal = theme::palette(ui.ctx());
        let q = self.query.trim().to_string();
        if q.is_empty() {
            let name = catalog::CATEGORIES
                .iter()
                .find(|c| c.id == self.category)
                .map_or("Popular", |c| c.name);
            egui::ComboBox::from_id_salt("catalog-category")
                .selected_text(name)
                .width(ui.available_width() - 8.)
                .show_ui(ui, |ui| {
                    for c in catalog::CATEGORIES {
                        ui.selectable_value(&mut self.category, c.id, c.name);
                    }
                });
        }
        let shown: Vec<catalog::Entry> = self
            .catalog
            .iter()
            .filter(|e| {
                if !q.is_empty() {
                    e.matches(&q)
                } else if self.category == "popular" {
                    e.popular
                } else {
                    e.category == self.category
                }
            })
            .cloned()
            .collect();
        if shown.is_empty() {
            ui.add_space(16.);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(
                        "No template matches. Try a shorter word, or a size such as 50x30.",
                    )
                    .color(pal.muted),
                )
            });
        }
        // A few previews are drawn per frame so the list appears at once.
        let mut budget = 3;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for e in &shown {
                    if out_of_sight(ui, ui.id().with(("catalog-card", &e.id)), 136.) {
                        continue;
                    }
                    if !self.catalog_thumbs.contains_key(&e.id)
                        && budget > 0
                        && ui.is_rect_visible(egui::Rect::from_min_size(
                            ui.cursor().min,
                            vec2(10., 120.),
                        ))
                    {
                        budget -= 1;
                        let project = e.build();
                        let dpi =
                            (300. / project.width.max(project.height) * 25.4).clamp(72., 300.);
                        let image = [dpi, 203., 300.]
                            .into_iter()
                            .filter(|d| *d >= dpi)
                            .find_map(|d| {
                                crate::render::render_preview_row(
                                    &project,
                                    Default::default(),
                                    d,
                                    font,
                                    false,
                                    0,
                                )
                                .ok()
                            });
                        if let Some(img) = image {
                            let texture = ui.ctx().load_texture(
                                format!("catalog-{}", e.id),
                                egui::ColorImage::from_rgba_unmultiplied(
                                    [img.width() as usize, img.height() as usize],
                                    img.as_raw(),
                                ),
                                egui::TextureOptions::LINEAR,
                            );
                            self.catalog_thumbs.insert(e.id.clone(), texture);
                        }
                        ui.ctx().request_repaint();
                    }
                    // As for saved labels: the card is registered before its contents, with
                    // last frame's rect, so a click anywhere on it opens the template.
                    let card_id = ui.id().with(("catalog-card", &e.id));
                    let last_rect = ui.ctx().data(|d| d.get_temp::<egui::Rect>(card_id));
                    let card = last_rect.map(|r| ui.interact(r, card_id, Sense::click()));
                    let frame = egui::Frame::new()
                        .fill(pal.raised)
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .corner_radius(10)
                        .inner_margin(10);
                    let inner = frame.show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.style_mut().interaction.selectable_labels = false;
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Label::new(RichText::new(&e.name).strong().size(14.5))
                                    .truncate(),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(RichText::new(e.size_label()).color(pal.muted));
                                },
                            );
                        });
                        let (rect, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 84.), Sense::hover());
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(6), pal.canvas);
                        let s = vec2(e.width, e.height);
                        let k = ((rect.width() - 16.) / s.x).min((rect.height() - 12.) / s.y);
                        let paper = egui::Rect::from_center_size(rect.center(), s * k);
                        let radius = if e.round {
                            (paper.width() / 2.) as u8
                        } else {
                            2
                        };
                        ui.painter()
                            .rect_filled(paper, CornerRadius::same(radius), Color32::WHITE);
                        if let Some(t) = self.catalog_thumbs.get(&e.id) {
                            ui.painter().image(
                                t.id(),
                                paper,
                                egui::Rect::from_min_max(egui::pos2(0., 0.), egui::pos2(1., 1.)),
                                Color32::WHITE,
                            );
                        }
                    });
                    let rect = inner.response.rect;
                    ui.ctx().data_mut(|d| d.insert_temp(card_id, rect));
                    if last_rect != Some(rect) {
                        ui.ctx().request_repaint();
                    }
                    if let Some(card) = card {
                        if card.hovered() {
                            ui.painter().rect_stroke(
                                rect,
                                CornerRadius::same(10),
                                Stroke::new(1.5_f32, pal.accent),
                                egui::StrokeKind::Inside,
                            );
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if card
                            .on_hover_text("Start a new label from this template")
                            .clicked()
                        {
                            events.push(TemplateEvent::OpenCatalog(e.id.clone()));
                        }
                    }
                    ui.add_space(8.);
                }
            });
    }

    fn thumbnail(
        &mut self,
        ctx: &egui::Context,
        library: &Library,
        meta: &Meta,
        font: &crate::fonts::LabelFont,
    ) -> Option<egui::TextureHandle> {
        if let Some((revision, texture)) = self.thumbs.get(&meta.id) {
            if *revision == meta.revision {
                return texture.clone();
            }
        }
        library.ensure_thumbnail(&meta.id, font);
        let texture = image::open(library.thumbnail_path(&meta.id))
            .ok()
            .map(|img| {
                let img = img.to_rgba8();
                ctx.load_texture(
                    format!("tpl-{}-{}", meta.id, meta.revision),
                    egui::ColorImage::from_rgba_unmultiplied(
                        [img.width() as usize, img.height() as usize],
                        img.as_raw(),
                    ),
                    egui::TextureOptions::LINEAR,
                )
            });
        self.thumbs
            .insert(meta.id.clone(), (meta.revision, texture.clone()));
        texture
    }

    /// For screenshots: open the ready-made catalogue.
    #[cfg(test)]
    pub fn show_ready(&mut self) {
        self.source = Source::Ready;
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        library: &mut Library,
        current: Option<&str>,
        font: &crate::fonts::LabelFont,
        cloud: &mut CloudPanel,
        events: &mut Vec<TemplateEvent>,
    ) {
        let pal = theme::palette(ui.ctx());
        if let Some(warning) = library.warning() {
            ui.colored_label(pal.danger, warning);
        }
        let all = library.list();
        // On a plan with a label limit, labels beyond it (least recently changed) are
        // read-only: they open and print, but cannot be saved.
        let plan = cloud.plan().clone();
        let limited = plan.source != "none";
        let locked: std::collections::HashSet<String> =
            if limited && plan.templates.is_some() || limited && !plan.can_design {
                let mut order: Vec<&Meta> = all.iter().collect();
                order.sort_by_key(|m| std::cmp::Reverse(Library::stamp_of(m)));
                order
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| !plan.template_editable(*i))
                    .map(|(_, m)| m.id.clone())
                    .collect()
            } else {
                Default::default()
            };
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text(theme::hint(ui, if self.source == Source::Ready {
                        "Search templates: price 50x30, cable…"
                    } else {
                        "Search names, tags, label text and data"
                    }))
                    .desired_width(ui.available_width() - 40.),
            );
            if theme::icon_button(ui, "plus", "Add the label you are editing").clicked() {
                events.push(TemplateEvent::AddCurrent);
            }
        });
        ui.horizontal(|ui| {
            for (source, label) in [
                (Source::Mine, format!("Mine ({})", all.len())),
                (Source::Ready, "Ready-made".to_string()),
            ] {
                let on = self.source == source;
                let r = ui.add(
                    egui::Button::new(
                        RichText::new(label)
                            .color(if on { pal.accent } else { pal.muted })
                            .strong(),
                    )
                    .fill(if on {
                        pal.accent_soft
                    } else {
                        Color32::TRANSPARENT
                    })
                    .stroke(Stroke::NONE),
                );
                let r = r.on_hover_text(match source {
                    Source::Mine => "Labels saved on this computer",
                    Source::Ready => "Designs to start from, by trade",
                });
                if r.clicked() {
                    self.source = source;
                }
            }
        });
        ui.separator();
        if self.source == Source::Ready {
            if limited && plan.id == "free" {
                ui.add_space(8.);
                egui::Frame::new().fill(pal.accent_soft).corner_radius(8).inner_margin(10).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Ready-made templates come with Solo and up").strong());
                    ui.label(RichText::new("Designs by trade and stock size to start from: price tags, shelf labels, shipping, cables and more.").color(pal.muted));
                    if theme::primary_button(ui, Some("star"), "See plans").clicked() {
                        events.push(TemplateEvent::Plans);
                    }
                });
                return;
            }
            self.ready(ui, font, events);
            return;
        }
        if !locked.is_empty() {
            ui.horizontal_wrapped(|ui| {
                let text = if plan.can_design {
                    format!(
                        "{} label{} read-only on the {} plan, which keeps {} editable.",
                        locked.len(),
                        if locked.len() == 1 { " is" } else { "s are" },
                        plan.name,
                        plan.templates.unwrap_or(0)
                    )
                } else {
                    "As a print-only member you print labels; designs are changed by editors."
                        .to_string()
                };
                ui.label(RichText::new(text).color(pal.warning).small());
                if plan.can_design && ui.small_button("See plans").clicked() {
                    events.push(TemplateEvent::Plans);
                }
            });
        }
        theme::checkbox(ui, &mut self.starred_only, "Starred only")
            .on_hover_text("Show the labels you starred");
        let q = self.query.trim().to_string();
        let starred = self.starred_only;
        let total = all.len();
        let matches: Vec<Meta> = all
            .into_iter()
            .filter(|m| m.matches(&q) && (!starred || m.favourite))
            .collect();
        if matches.is_empty() {
            ui.add_space(16.);
            ui.vertical_centered(|ui| {
                ui.add(theme::icon_image(ui, "templates", 32., pal.muted));
                ui.add_space(6.);
                ui.label(
                    RichText::new(if q.is_empty() {
                        "Labels you open or save are stored here."
                    } else {
                        "No template matches."
                    })
                    .color(pal.muted),
                );
            });
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_height(ui.available_height() - 70.)
            .show(ui, |ui| {
                for meta in &matches {
                    // One being renamed or about to be deleted stays, with what was typed.
                    let busy = self.confirm_delete.as_ref() == Some(&meta.id) || self.editing.as_ref().is_some_and(|(id, ..)| *id == meta.id);
                    if !busy && out_of_sight(ui, ui.id().with(("template-card", &meta.id)), 172.) {
                        continue;
                    }
                    self.card(
                        ui,
                        library,
                        meta,
                        current == Some(meta.id.as_str()),
                        font,
                        cloud.signed_in(),
                        &plan,
                        locked.contains(&meta.id),
                        events,
                    );
                    ui.add_space(8.);
                }
            });
        ui.separator();
        ui.horizontal(|ui| {
            if theme::secondary_button(ui, Some("file-plus"), "Import files…").on_hover_text("Add .btw, .wdfx or .lsp files to the library without opening them").clicked() {
                if let Some(paths) = rfd::FileDialog::new()
                    .add_filter("Labels", crate::formats::OPEN_EXTENSIONS)
                    .pick_files()
                {
                    if limited && !plan.may_add_template(total + paths.len().saturating_sub(1)) {
                        let room = plan.templates.map_or(0, |t| (t as usize).saturating_sub(total));
                        events.push(TemplateEvent::Message(format!("The {} plan keeps {} labels; there is room for {room} more. Choose a plan for unlimited labels.", plan.name, plan.templates.unwrap_or(0)), true));
                        events.push(TemplateEvent::Plans);
                        return;
                    }
                    let (ok, errors) = library.import_files(&paths, font);
                    let mut text = format!("Imported {ok} template{}", if ok == 1 { "" } else { "s" });
                    if !errors.is_empty() {
                        text.push_str(&format!("; failed: {}", errors.join("; ")));
                    }
                    events.push(TemplateEvent::Message(text, !errors.is_empty()));
                }
            }
            if theme::icon_button(ui, "folder-open", &format!("Open library folder\n{}", library.dir().display())).clicked() {
                crate::paths::show_folder(library.dir());
            }
        });
    }

    fn card(
        &mut self,
        ui: &mut egui::Ui,
        library: &mut Library,
        meta: &Meta,
        is_current: bool,
        font: &crate::fonts::LabelFont,
        signed_in: bool,
        plan: &crate::sync::account::Plan,
        locked: bool,
        events: &mut Vec<TemplateEvent>,
    ) {
        let pal = theme::palette(ui.ctx());
        let thumb = self.thumbnail(ui.ctx(), library, meta, font);
        // The whole card opens the template. It is registered before its contents (using
        // last frame's rect) so the buttons on top still get their clicks and tooltips.
        let card_id = ui.id().with(("template-card", &meta.id));
        let last_rect = ui.ctx().data(|d| d.get_temp::<egui::Rect>(card_id));
        let card = last_rect.map(|r| ui.interact(r, card_id, Sense::click()));
        let frame = egui::Frame::new()
            .fill(pal.raised)
            .stroke(Stroke::new(
                if is_current { 1.5_f32 } else { 1.0_f32 },
                if is_current { pal.accent } else { pal.border },
            ))
            .corner_radius(10)
            .inner_margin(10);
        let inner = frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.style_mut().interaction.selectable_labels = false;
            // Title bar like Weida's card header.
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(RichText::new(&meta.name).strong().size(14.5)).truncate());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{:.0} × {:.0}", meta.width, meta.height))
                            .color(pal.muted),
                    );
                });
            });
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 76.), Sense::hover());
            ui.painter()
                .rect_filled(rect, CornerRadius::same(6), pal.canvas);
            // White label stock, so dark ink shows in the dark theme too.
            let s = thumb
                .as_ref()
                .map_or(vec2(meta.width, meta.height).max(Vec2::splat(1.)), |t| {
                    t.size_vec2()
                });
            let k = ((rect.width() - 16.) / s.x).min((rect.height() - 12.) / s.y);
            let paper = egui::Rect::from_center_size(rect.center(), s * k);
            ui.painter()
                .rect_filled(paper, CornerRadius::same(2), Color32::WHITE);
            match &thumb {
                Some(t) => {
                    ui.painter().image(
                        t.id(),
                        paper,
                        egui::Rect::from_min_max(egui::pos2(0., 0.), egui::pos2(1., 1.)),
                        Color32::WHITE,
                    );
                }
                None => {
                    ui.painter().text(
                        paper.center(),
                        egui::Align2::CENTER_CENTER,
                        "No preview",
                        egui::FontId::proportional(11.),
                        Color32::GRAY,
                    );
                }
            }
            ui.horizontal_wrapped(|ui| {
                let label = match meta.format.as_str() {
                    "btw" => "BarTender",
                    "wdfx" => "Weida",
                    "zpl" => "ZPL",
                    _ => "LL Studio",
                };
                theme::chip(ui, label, pal.accent);
                if meta.records > 0 {
                    theme::chip(ui, &format!("{} records", meta.records), pal.muted);
                }
                if !meta.tag.is_empty() {
                    theme::chip(ui, &meta.tag, pal.success);
                }
                if is_current {
                    theme::chip(ui, "open", pal.warning);
                }
                if locked {
                    theme::chip(ui, "read-only", pal.muted).on_hover_text(
                        "Opens and prints; saving changes needs a plan with more labels",
                    );
                }
                if meta.cloud {
                    let synced = meta.synced == meta.revision;
                    theme::chip(
                        ui,
                        if synced {
                            "in the cloud"
                        } else {
                            "waiting to sync"
                        },
                        if synced { pal.success } else { pal.muted },
                    );
                }
            });
            if let Some((id, name, tag)) = &mut self.editing {
                if *id == meta.id {
                    ui.add(
                        egui::TextEdit::singleline(name)
                            .hint_text(theme::hint(ui, "Name"))
                            .desired_width(f32::INFINITY),
                    );
                    ui.add(
                        egui::TextEdit::singleline(tag)
                            .hint_text(theme::hint(ui, "Tag"))
                            .desired_width(f32::INFINITY),
                    );
                    let mut done = None;
                    ui.horizontal(|ui| {
                        if ui
                            .button("Save")
                            .on_hover_text("Save name and tag")
                            .clicked()
                        {
                            done = Some(true);
                        }
                        if ui
                            .button("Cancel")
                            .on_hover_text("Discard changes")
                            .clicked()
                        {
                            done = Some(false);
                        }
                    });
                    if let Some(save) = done {
                        if save {
                            if let Err(e) = library.rename(id, name.trim(), tag.trim()) {
                                events.push(TemplateEvent::Message(e, true));
                            }
                            events.push(TemplateEvent::Changed);
                        }
                        self.editing = None;
                    }
                    return;
                }
            }
            if self.confirm_delete.as_deref() == Some(meta.id.as_str()) {
                ui.horizontal(|ui| {
                    ui.colored_label(pal.danger, if meta.cloud && plan.in_team() { "Delete it for the whole team?" } else { "Delete this template?" });
                    if ui
                        .button("Delete")
                        .on_hover_text("Remove it from the library (the original file stays)")
                        .clicked()
                    {
                        events.push(TemplateEvent::Changed);
                        match library.delete(&meta.id) {
                            Ok(()) => events.push(TemplateEvent::Message(
                                format!("Deleted {}", meta.name),
                                false,
                            )),
                            Err(e) => events.push(TemplateEvent::Message(e, true)),
                        }
                        self.confirm_delete = None;
                    }
                    if ui.button("Keep").on_hover_text("Cancel").clicked() {
                        self.confirm_delete = None;
                    }
                });
                return;
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.;
                // Print-only members use the team's labels as they are.
                let (design, team) = (plan.can_design || !signed_in, signed_in && plan.in_team());
                if theme::icon_toggle(
                    ui,
                    "star",
                    if meta.favourite {
                        "Remove the star"
                    } else {
                        "Star, to find it quickly"
                    },
                    meta.favourite,
                )
                .clicked()
                {
                    let _ = library.set_favourite(&meta.id, !meta.favourite);
                }
                let tip = if !signed_in {
                    "Keep in the cloud (sign in under Account first)"
                } else if meta.cloud && team {
                    "Shared with your team. Click to stop: it stays on your own devices, and the team loses it."
                } else if !meta.cloud && team {
                    "Only on this PC. Click to share it with your team."
                } else if meta.cloud {
                    "In the cloud and on your other devices. Click to take it out."
                } else {
                    "Keep in the cloud, so it is on your phone too"
                };
                if design && theme::icon_toggle(
                    ui,
                    if meta.cloud { "cloud" } else { "cloud-upload" },
                    tip,
                    meta.cloud,
                )
                .clicked()
                {
                    if signed_in || meta.cloud {
                        let _ = library.set_cloud(&meta.id, !meta.cloud);
                        events.push(TemplateEvent::Changed);
                    } else {
                        events.push(TemplateEvent::Message(
                            "Sign in using the profile icon at the top to keep labels in the cloud".into(),
                            true,
                        ));
                    }
                }
                if team && meta.cloud && matches!(plan.role.as_str(), "owner" | "admin") && theme::icon_button(ui, "lock", "Who can use this label").clicked() {
                    events.push(TemplateEvent::Access(meta.name.clone()));
                }
                if design && theme::icon_button(ui, "type", "Rename or tag").clicked() {
                    self.editing = Some((meta.id.clone(), meta.name.clone(), meta.tag.clone()));
                }
                if design && theme::icon_button(ui, "copy", "Duplicate this template").clicked() {
                    match library.duplicate(&meta.id, font) {
                        Ok(_) => events.push(TemplateEvent::Message(
                            format!("Duplicated {}", meta.name),
                            false,
                        )),
                        Err(e) => events.push(TemplateEvent::Message(e, true)),
                    }
                }
                let menu = ui.menu_image_button(theme::icon_image(ui, "file-down", 16., pal.text), |ui| {
                    ui.set_min_width(190.);
                    if ui.button("LL Studio project…").on_hover_text("Also Weida, or BarTender for imported .btw files").clicked() {
                        self.export(library, meta, font, events);
                        ui.close_menu();
                    }
                    ui.separator();
                    for (label, kind) in [("PNG image…", Picture::Png), ("JPG image…", Picture::Jpg), ("PDF…", Picture::Pdf)] {
                        if ui.button(label).clicked() {
                            export_picture(library, meta, font, kind, events);
                            ui.close_menu();
                        }
                    }
                });
                menu.response.on_hover_text("Export as a project file, an image or a PDF");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if design && theme::icon_button(ui, "trash", "Delete from Templates").clicked() {
                        self.confirm_delete = Some(meta.id.clone());
                    }
                });
            });
        });
        let rect = inner.response.rect;
        ui.ctx().data_mut(|d| d.insert_temp(card_id, rect));
        if last_rect != Some(rect) {
            ui.ctx().request_repaint();
        }
        let Some(card) = card else { return };
        if card.hovered() {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(10),
                Stroke::new(1.5_f32, pal.accent),
                egui::StrokeKind::Inside,
            );
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let card = card.on_hover_text(if is_current {
            "Open in the editor (already open)"
        } else {
            "Open in the editor"
        });
        if card.clicked() && self.editing.is_none() && self.confirm_delete.is_none() {
            events.push(TemplateEvent::Open(meta.id.clone()));
        }
    }

    fn export(
        &self,
        library: &Library,
        meta: &Meta,
        font: &crate::fonts::LabelFont,
        events: &mut Vec<TemplateEvent>,
    ) {
        let Ok(project) = library.load(&meta.id) else {
            events.push(TemplateEvent::Message(
                "Template file is missing".into(),
                true,
            ));
            return;
        };
        let mut dialog = rfd::FileDialog::new()
            .add_filter("LL Studio project", &["lsp"])
            .add_filter("Weida template", &["wdfx"])
            .set_file_name(format!(
                "{}.lsp",
                meta.name
                    .replace(['<', '>', ':', '"', '/', '\\', '|', '?', '*'], "_")
            ));
        let native = meta
            .source
            .as_deref()
            .map(std::path::PathBuf::from)
            .filter(|p| {
                p.exists()
                    && crate::formats::Format::of(p) == crate::formats::Format::Btw
            });
        if native.is_some() {
            dialog = dialog.add_filter("BarTender document", &["btw"]);
        }
        if let Some(path) = dialog.save_file() {
            match crate::formats::save(&path, &project, native.as_deref(), font) {
                Ok(m) => events.push(TemplateEvent::Message(m, false)),
                Err(e) => events.push(TemplateEvent::Message(e, true)),
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Picture {
    Png,
    Jpg,
    Pdf,
}

/// Saves the template's first page as a 300 dpi picture or a PDF at its real size.
fn export_picture(
    library: &Library,
    meta: &Meta,
    font: &crate::fonts::LabelFont,
    kind: Picture,
    events: &mut Vec<TemplateEvent>,
) {
    let Ok(project) = library.load(&meta.id) else {
        events.push(TemplateEvent::Message("Template file is missing".into(), true));
        return;
    };
    let (filter, ext) = match kind {
        Picture::Png => ("PNG image", "png"),
        Picture::Jpg => ("JPG image", "jpg"),
        Picture::Pdf => ("PDF", "pdf"),
    };
    let name = meta
        .name
        .replace(['<', '>', ':', '"', '/', '\\', '|', '?', '*'], "_");
    let Some(path) = rfd::FileDialog::new()
        .add_filter(filter, if kind == Picture::Jpg { &["jpg", "jpeg"] } else { std::slice::from_ref(&ext) })
        .set_file_name(format!("{name}.{ext}"))
        .save_file()
    else {
        return;
    };
    match save_picture(&path, &project, font, kind) {
        Ok(()) => events.push(TemplateEvent::Message(format!("Saved {}", path.display()), false)),
        Err(e) => events.push(TemplateEvent::Message(e, true)),
    }
}

fn save_picture(
    path: &std::path::Path,
    project: &crate::model::Project,
    font: &crate::fonts::LabelFont,
    kind: Picture,
) -> Result<(), String> {
    use crate::{model::Calibration, render};
    if kind == Picture::Pdf {
        return crate::pdf_export::export(path, project, Calibration::default(), font, 1, 1);
    }
    let page = render::render_pages(project, Calibration::default(), 300., font, false, &[0], &|_| {})?
        .into_iter()
        .next()
        .ok_or("Nothing to export")?;
    render::save_picture(&page, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A template saves as a PNG, a JPG (on white) and a one-page PDF.
    #[test]
    fn a_template_exports_as_png_jpg_and_pdf() {
        let font = crate::render::load_font().unwrap();
        let project = crate::model::Project::default();
        let dir = std::env::temp_dir().join(format!("ls-tpl-export-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (kind, ext) in [(Picture::Png, "png"), (Picture::Jpg, "jpg"), (Picture::Pdf, "pdf")] {
            let path = dir.join(format!("t.{ext}"));
            save_picture(&path, &project, &font, kind).unwrap();
            let bytes = std::fs::read(&path).unwrap();
            match kind {
                Picture::Png => assert_eq!(&bytes[1..4], b"PNG"),
                Picture::Jpg => assert_eq!(&bytes[..2], [0xFF, 0xD8]),
                Picture::Pdf => assert!(bytes.starts_with(b"%PDF")),
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
