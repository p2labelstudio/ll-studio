//! Finding a record: search its data or printed text, type its number, or scan its code
//! with a barcode scanner (it types the code and Enter into the search box). The same
//! search as the phone's record list (`crate::records`).
use super::theme;
use eframe::egui::{self, vec2, RichText};
use crate::{model::Project, records};

pub struct RecordSearch {
    pub open: bool,
    query: String,
    /// The search last run: (query, document generation) and its answer.
    last: Option<((String, u64), records::Search)>,
    focus: bool,
}

impl RecordSearch {
    pub fn new() -> Self {
        Self {
            open: false,
            query: String::new(),
            last: None,
            focus: false,
        }
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.focus = self.open;
    }

    /// Draws the window; returns the record (page) to show when one is picked.
    pub fn window(
        &mut self,
        ctx: &egui::Context,
        project: &Project,
        generation: u64,
        current: usize,
    ) -> Option<usize> {
        if !self.open {
            return None;
        }
        let pal = theme::palette(ctx);
        let key = (self.query.trim().to_string(), generation);
        if self.last.as_ref().map(|(k, _)| k) != Some(&key) {
            let found = records::find(project, &key.0);
            self.last = Some((key, found));
        }
        let unit = if project.data.is_some() {
            "record"
        } else {
            "label"
        };
        let mut picked = None;
        let mut open = self.open;
        egui::Window::new("Find a record")
            .id(egui::Id::new("record-search"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size(vec2(460., 520.))
            .anchor(egui::Align2::LEFT_BOTTOM, vec2(250., -40.))
            .show(ctx, |ui| {
                let Some((_, found)) = &self.last else { return };
                ui.horizontal(|ui| {
                    ui.add(theme::icon_image(ui, "search", 16., pal.muted));
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut self.query)
                            .hint_text(theme::hint(ui, format!(
                                "Search the data, type a {unit} number, or scan a code"
                            )))
                            .desired_width(f32::INFINITY),
                    );
                    if std::mem::take(&mut self.focus) {
                        edit.request_focus();
                    }
                    // Enter (what a barcode scanner sends after the code) goes to the best match.
                    if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        let exact: Vec<&records::Found> =
                            found.results.iter().filter(|f| f.exact).collect();
                        let first = if exact.len() == 1 {
                            Some(exact[0])
                        } else {
                            found.results.first()
                        };
                        if let Some(f) = first {
                            picked = Some(f.page);
                        }
                    }
                });
                let q = self.query.trim();
                ui.label(
                    RichText::new(if q.is_empty() {
                        format!("{} {unit}s · now {}", found.pages, current + 1)
                    } else {
                        match found.total {
                            0 => format!("No {unit} holds “{q}”"),
                            1 => format!("1 {unit} holds “{q}”"),
                            n => format!("{n} {unit}s hold “{q}”"),
                        }
                    })
                    .color(pal.muted)
                    .small(),
                );
                ui.separator();
                let row_height = 34.;
                let results = &found.results;
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show_rows(ui, row_height, results.len(), |ui, range| {
                        for f in &results[range] {
                            let here = f.page == current && !f.number;
                            let (rect, response) = ui.allocate_exact_size(
                                vec2(ui.available_width(), row_height),
                                egui::Sense::click(),
                            );
                            if here {
                                ui.painter().rect_filled(rect, 6., pal.accent_soft);
                            } else if response.hovered() {
                                ui.painter().rect_filled(rect, 6., pal.raised);
                            }
                            let mut child = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(rect.shrink2(vec2(8., 2.)))
                                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                            );
                            child.add_sized(
                                [44., row_height - 4.],
                                egui::Label::new(
                                    RichText::new(format!("{}", f.page + 1))
                                        .strong()
                                        .color(if here { pal.accent } else { pal.muted }),
                                ),
                            );
                            if f.number {
                                child.label(
                                    RichText::new(format!("Go to {unit} {}", f.page + 1))
                                        .color(pal.accent)
                                        .strong(),
                                );
                            } else {
                                child.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 0.;
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(f.cells.join("   ·   ")).color(pal.text),
                                        )
                                        .truncate(),
                                    );
                                    let shown =
                                        f.cells.iter().any(|c| f.text.ends_with(c.as_str()));
                                    if !q.is_empty() && !f.text.is_empty() && !shown {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&f.text).small().color(pal.muted),
                                            )
                                            .truncate(),
                                        );
                                    }
                                });
                            }
                            if f.exact {
                                child.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        theme::chip(ui, "Exact", pal.success);
                                    },
                                );
                            }
                            if response
                                .on_hover_text(format!("Show {unit} {}", f.page + 1))
                                .clicked()
                            {
                                picked = Some(f.page);
                            }
                        }
                    });
            });
        self.open = open && picked.is_none();
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.open = false;
        }
        picked
    }
}
