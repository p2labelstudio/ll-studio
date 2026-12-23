//! Data tab: import, browse, search and pick records; edit the current record.
use super::document::Document;
use super::theme::{self, section};
use eframe::egui::{self, RichText, Sense, Vec2};
use crate::data;
use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::Arc,
};

pub struct DataPanel {
    pub query: String,
    /// Records ticked for "print selected".
    pub picked: BTreeSet<usize>,
    path: Option<PathBuf>,
    sheets: Vec<String>,
    sheet: usize,
}

/// Extra ways to load data an edition adds (`ext::Extension::data_sources`): draws its
/// buttons and returns a table once one is loaded.
pub type MoreSources<'a> = &'a mut dyn FnMut(&mut egui::Ui) -> Option<Result<data::DataSource, String>>;

pub enum DataEvent {
    Imported(&'static str),
    GoTo(usize),
    Message(String, bool),
    /// Forget a kept data file (its id).
    Forget(String),
}

impl DataPanel {
    pub fn new() -> Self {
        Self {
            query: String::new(),
            picked: BTreeSet::new(),
            path: None,
            sheets: Vec::new(),
            sheet: 0,
        }
    }

    pub fn reset(&mut self) {
        self.picked.clear();
        self.path = None;
        self.sheets.clear();
        self.query.clear();
    }

    /// Loads a CSV/workbook into the document.
    pub fn import_path(&mut self, doc: &mut Document, path: PathBuf, events: &mut Vec<DataEvent>) {
        match data::sheets(&path).and_then(|sheets| data::load(&path, 0).map(|t| (sheets, t))) {
            Ok((sheets, table)) => {
                let csv = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv"));
                events.push(DataEvent::Imported(if csv { "csv" } else { "excel" }));
                events.push(DataEvent::Message(
                    format!(
                        "Loaded {} records with {} columns",
                        table.count(),
                        table.headers.len()
                    ),
                    false,
                ));
                doc.apply(|p| p.data = Some(Arc::new(table)));
                self.sheets = sheets;
                self.sheet = 0;
                self.path = Some(path);
                self.picked.clear();
                self.query.clear();
                events.push(DataEvent::GoTo(0));
            }
            Err(e) => events.push(DataEvent::Message(
                format!("Could not import data: {e}"),
                true,
            )),
        }
    }

    /// Uses a table another source loaded (a database, a live sheet).
    fn loaded(&mut self, doc: &mut Document, result: Result<data::DataSource, String>, events: &mut Vec<DataEvent>) {
        match result {
            Ok(table) => {
                events.push(DataEvent::Message(format!("Loaded {} records", table.count()), false));
                doc.apply(|p| p.data = Some(Arc::new(table)));
                self.path = None;
                self.sheets.clear();
                self.picked.clear();
                events.push(DataEvent::GoTo(0));
            }
            Err(e) => events.push(DataEvent::Message(e, true)),
        }
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        doc: &mut Document,
        record: usize,
        events: &mut Vec<DataEvent>,
        saved: &[(String, serde_json::Value)],
        more: MoreSources,
    ) {
        let pal = theme::palette(ui.ctx());
        let Some(table) = doc.project.data.clone() else {
            ui.add_space(12.);
            ui.vertical_centered(|ui| {
                ui.add(theme::icon_image(ui, "database", 36., pal.muted));
                ui.add_space(6.);
                ui.heading("Merge data into labels");
                ui.label(RichText::new("Each record becomes one label. Insert columns into any text, barcode or QR code.").color(pal.muted));
            });
            if !saved.is_empty() {
                ui.add_space(8.);
                section(ui, "Your data files");
                ui.label(
                    RichText::new("Spreadsheets you printed from here or on your phone.")
                        .color(pal.muted),
                );
                for (id, body) in saved {
                    ui.horizontal(|ui| {
                        let rows = body["rows"].as_array().map_or(0, |r| r.len());
                        ui.label(format!(
                            "{} · {rows} rows",
                            body["name"].as_str().unwrap_or(id)
                        ));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .small_button("Forget")
                                .on_hover_text("Remove from your data files")
                                .clicked()
                            {
                                events.push(DataEvent::Forget(id.clone()));
                            }
                            if ui
                                .small_button("Use")
                                .on_hover_text("Attach to this label")
                                .clicked()
                            {
                                let strings = |v: &serde_json::Value| {
                                    v.as_array()
                                        .map(|a| {
                                            a.iter()
                                                .map(|c| c.as_str().unwrap_or("").to_string())
                                                .collect::<Vec<_>>()
                                        })
                                        .unwrap_or_default()
                                };
                                let table = data::DataSource {
                                    source_rows: Vec::new(),
                                    exact: serde_json::from_value(body["exact"].clone()).unwrap_or_default(),
                                    name: body["name"].as_str().unwrap_or("Data").to_string(),
                                    sheet: body["sheet"].as_str().unwrap_or("").to_string(),
                                    headers: strings(&body["headers"]),
                                    rows: body["rows"]
                                        .as_array()
                                        .map(|r| r.iter().map(&strings).collect())
                                        .unwrap_or_default(),
                                };
                                match table.validate() {
                                    Ok(()) => {
                                        events.push(DataEvent::Message(
                                            format!("{} attached", table.name),
                                            false,
                                        ));
                                        doc.apply(|p| p.data = Some(Arc::new(table)));
                                        self.path = None;
                                        self.sheets.clear();
                                        self.picked.clear();
                                        events.push(DataEvent::GoTo(0));
                                    }
                                    Err(e) => events.push(DataEvent::Message(e, true)),
                                }
                            }
                        });
                    });
                }
            }
            ui.add_space(12.);
            let import = theme::primary_button(ui, Some("file-down"), "Import CSV or Excel…")
                .on_hover_text("Each row becomes one label; columns fill {{Column}} fields");
            super::tour::mark(ui, "tour-data", import.rect);
            if import.clicked() {
                if let Some(path) = pick_data_file() {
                    self.import_path(doc, path, events);
                }
            }
            ui.add_space(4.);
            if theme::secondary_button(ui, Some("plus"), "Type values by hand")
                .on_hover_text("Start an empty table and enter records yourself")
                .clicked()
            {
                create_manual(doc);
                events.push(DataEvent::GoTo(0));
            }
            if let Some(result) = more(ui) {
                self.loaded(doc, result, events);
            }
            return;
        };

        // Source card.
        egui::Frame::new()
            .fill(pal.raised)
            .corner_radius(10)
            .inner_margin(10)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add(theme::icon_image(ui, "database", 18., pal.accent));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&table.name).strong());
                        ui.small(
                            RichText::new(format!(
                                "{} records · {} columns · {}",
                                table.count(),
                                table.headers.len(),
                                table.sheet
                            ))
                            .color(pal.muted),
                        );
                    });
                });
                if self.sheets.len() > 1 {
                    let mut sheet = self.sheet;
                    egui::ComboBox::from_id_salt("sheet")
                        .selected_text(self.sheets[sheet].clone())
                        .show_ui(ui, |ui| {
                            for (i, s) in self.sheets.iter().enumerate() {
                                ui.selectable_value(&mut sheet, i, s)
                                    .on_hover_text("Use this worksheet");
                            }
                        });
                    if sheet != self.sheet {
                        if let Some(path) = &self.path {
                            match data::load(path, sheet) {
                                Ok(t) => {
                                    doc.apply(|p| p.data = Some(Arc::new(t)));
                                    self.sheet = sheet;
                                    // The ticks were rows of the other sheet.
                                    self.picked.clear();
                                    self.query.clear();
                                    events.push(DataEvent::GoTo(0));
                                }
                                Err(e) => events.push(DataEvent::Message(e, true)),
                            }
                        }
                    }
                }
                ui.horizontal(|ui| {
                    if ui.small_button("Replace…").clicked() {
                        if let Some(path) = pick_data_file() {
                            self.import_path(doc, path, events);
                        }
                    }
                    if ui.small_button("Remove data").clicked() {
                        doc.apply(|p| p.data = None);
                        self.reset();
                    }
                });
            });
        if let Some(result) = more(ui) {
            self.loaded(doc, result, events);
        }

        // How many of each record: a column of the sheet (0 or blank skips the record).
        let column = doc.project.copies_column.clone().filter(|_| crate::print_plan::has_quantities(&doc.project));
        theme::row(ui, "Copies", |ui| {
            egui::ComboBox::from_id_salt("copies-column")
                .selected_text(column.as_ref().map_or("One of each record".to_string(), |c| format!("From “{c}”")))
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    if ui.selectable_label(column.is_none(), "One of each record").clicked() {
                        doc.apply(|p| p.copies_column = None);
                    }
                    for h in &table.headers {
                        if ui.selectable_label(column.as_ref() == Some(h), h).on_hover_text("Each record prints this many times; 0 or blank skips it").clicked() {
                            doc.apply(|p| p.copies_column = Some(h.clone()));
                        }
                    }
                });
        });

        section(ui, "Records");
        ui.add(
            egui::TextEdit::singleline(&mut self.query)
                .hint_text(theme::hint(ui, "Search all columns"))
                .desired_width(f32::INFINITY),
        );
        let query = self.query.to_lowercase();
        let rows: Vec<usize> = (0..table.count())
            .filter(|r| {
                query.is_empty()
                    || table.rows[*r]
                        .iter()
                        .any(|v| v.to_lowercase().contains(&query))
            })
            .collect();
        ui.horizontal(|ui| {
            ui.small(
                RichText::new(format!(
                    "{} shown · {} ticked",
                    rows.len(),
                    self.picked.len()
                ))
                .color(pal.muted),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !self.picked.is_empty() && ui.small_button("Clear").clicked() {
                    self.picked.clear();
                }
                if ui.small_button("Tick shown").clicked() {
                    self.picked.extend(rows.iter().copied());
                }
            });
        });
        let cols = table.headers.len().min(3);
        let row_h = 24.;
        // Amounts line up on the right, words on the left.
        let numeric: Vec<bool> = (0..cols)
            .map(|c| {
                let mut values = table.rows.iter().take(200).map(|r| r[c].trim()).filter(|v| !v.is_empty()).peekable();
                values.peek().is_some() && values.all(|v| v.len() < 16 && v.bytes().any(|b| b.is_ascii_digit()) && v.chars().all(|ch| ch.is_ascii_digit() || " .,-+%$€£₹".contains(ch)))
            })
            .collect();
        let per_page = doc.project.grid.count();
        egui::Frame::new()
            .stroke(egui::Stroke::new(1.0_f32, pal.border))
            .corner_radius(8)
            .inner_margin(2)
            .show(ui, |ui| {
                // Before anything is placed: setting it later would start again from the top.
                ui.set_height(260. + row_h);
                // The same places as in the rows below: tick, number, then the columns.
                let (head, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::hover());
                let head = head.shrink2(Vec2::new(4., 2.));
                let cells = |row: egui::Rect| {
                    let left = row.left() + 62.;
                    let width = ((row.right() - left) / cols.max(1) as f32).max(40.);
                    (0..cols).map(move |c| egui::Rect::from_min_max(egui::pos2(left + c as f32 * width, row.top()), egui::pos2(left + (c + 1) as f32 * width - 8., row.bottom()))).collect::<Vec<_>>()
                };
                for (c, cell) in cells(head).into_iter().enumerate() {
                    cell_text(ui, cell, RichText::new(&table.headers[c]).color(pal.muted).small().strong(), numeric[c]);
                }
                ui.separator();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show_rows(ui, row_h, rows.len(), |ui, range| {
                        for r in &rows[range] {
                            let r = *r;
                            let (rect, response) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), row_h),
                                Sense::click(),
                            );
                            let current = r / per_page == record;
                            if current {
                                ui.painter().rect_filled(rect, 4., pal.accent_soft);
                            } else if response.hovered() {
                                ui.painter().rect_filled(rect, 4., pal.raised);
                            }
                            let mut child = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(rect.shrink2(Vec2::new(4., 2.)))
                                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                            );
                            // A tick box is square; round ones mean "one of these".
                            child.visuals_mut().widgets.inactive.corner_radius = egui::CornerRadius::same(3);
                            child.visuals_mut().widgets.hovered.corner_radius = egui::CornerRadius::same(3);
                            child.visuals_mut().widgets.active.corner_radius = egui::CornerRadius::same(3);
                            let mut ticked = self.picked.contains(&r);
                            if child
                                .checkbox(&mut ticked, "")
                                .on_hover_text("Tick to print only chosen records")
                                .changed()
                            {
                                if ticked {
                                    self.picked.insert(r);
                                } else {
                                    self.picked.remove(&r);
                                }
                            }
                            let line = rect.shrink2(Vec2::new(4., 2.));
                            let number = egui::Rect::from_min_max(egui::pos2(line.left() + 24., line.top()), egui::pos2(line.left() + 54., line.bottom()));
                            cell_text(ui, number, RichText::new(format!("{}", r + 1)).color(pal.muted).small(), true);
                            for (c, cell) in cells(line).into_iter().enumerate() {
                                cell_text(ui, cell, RichText::new(table.rows[r][c].as_str()), numeric[c]);
                            }
                            response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, current, format!("Record {}: {}", r + 1, table.rows[r].iter().take(cols).cloned().collect::<Vec<_>>().join(", "))));
                            if response.clicked() {
                                events.push(DataEvent::GoTo(r / per_page));
                            }
                        }
                    });
            });

        section(ui, "Current record");
        let first = record * per_page;
        for r in first..(first + per_page).min(table.count()) {
            if per_page > 1 {
                ui.small(RichText::new(format!("Record {}", r + 1)).color(pal.muted));
            }
            egui::Grid::new(("record", r))
                .num_columns(2)
                .spacing([8., 4.])
                .show(ui, |ui| {
                    for (c, header) in table.headers.iter().enumerate() {
                        ui.label(RichText::new(header).color(pal.muted));
                        let mut value = table.rows[r][c].clone();
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut value).desired_width(f32::INFINITY),
                            )
                            .changed()
                        {
                            if let Some(data) = doc.edit().data.as_mut() {
                                Arc::make_mut(data).set_cell(r, c, value);
                            }
                        }
                        ui.end_row();
                    }
                });
        }
        if table.name == "Manual entry" && ui.small_button("Add record").clicked() {
            if let Some(data) = doc.edit().data.as_mut() {
                let d = Arc::make_mut(data);
                d.rows.push(vec![String::new(); d.headers.len()]);
                events.push(DataEvent::GoTo((d.rows.len() - 1) / per_page));
            }
        }
    }
}

/// One cell: cut short with the full text on hover, on the left or (amounts) on the right.
fn cell_text(ui: &mut egui::Ui, rect: egui::Rect, text: RichText, right: bool) {
    let layout = if right { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
    ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout)).add(egui::Label::new(text).truncate().selectable(false));
}

pub fn pick_data_file() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Data", &["csv", "txt", "xlsx", "xls", "xlsb", "ods"])
        .pick_file()
}

pub fn is_data_file(path: &std::path::Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("csv" | "txt" | "xlsx" | "xls" | "xlsb" | "ods")
    )
}

/// One-record table with a column per `{{field}}` used in the design.
pub fn create_manual(doc: &mut Document) {
    let mut headers = BTreeSet::new();
    for e in &doc.project.elements {
        for tail in e.content.split("{{").skip(1) {
            if let Some((field, _)) = tail.split_once("}}") {
                let field = field.trim();
                if !field.is_empty() && !data::is_macro(field) {
                    headers.insert(field.to_string());
                }
            }
        }
    }
    if headers.is_empty() {
        headers.insert("Value".into());
    }
    let headers: Vec<String> = headers.into_iter().collect();
    doc.apply(|p| {
        p.data = Some(Arc::new(data::DataSource {
            source_rows: Vec::new(),
            exact: Vec::new(),
            name: "Manual entry".into(),
            sheet: "Typed values".into(),
            rows: vec![vec![String::new(); headers.len()]],
            headers,
        }))
    });
}
