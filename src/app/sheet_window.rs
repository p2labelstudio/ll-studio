//! "Labels from Excel": which sheet, which columns, one of them as a barcode, how many of
//! each and the label's size, chosen before the label opens (as on the phone).
use super::theme::{self, section};
use crate::{
    data::{self, DataSource},
    starter,
};
use eframe::egui::{self, RichText};
use std::path::PathBuf;

pub struct SheetWindow {
    open: Option<Choice>,
}

struct Choice {
    path: PathBuf,
    sheets: Vec<String>,
    sheet: usize,
    source: DataSource,
    /// Columns to print, in the sheet's order.
    keep: Vec<bool>,
    barcode: Option<String>,
    /// The column that holds how many of each to print.
    copies: Option<String>,
    size: (f32, f32),
    problem: Option<String>,
}

/// The label to start: its data (chosen columns only), and how to lay it out.
pub struct FromSheet {
    pub path: PathBuf,
    pub sheets: Vec<String>,
    pub sheet: usize,
    pub source: DataSource,
    pub barcode: Option<String>,
    pub copies: Option<String>,
    pub size: (f32, f32),
}

const SIZES: [(f32, f32); 7] = [(50., 25.), (50., 30.), (40., 30.), (60., 40.), (50.8, 25.4), (100., 50.), (101.6, 152.4)];

impl Choice {
    fn new(path: PathBuf) -> Result<Self, String> {
        let sheets = data::sheets(&path)?;
        let source = data::load(&path, 0)?;
        let mut choice = Self { path, sheets, sheet: 0, source, keep: Vec::new(), barcode: None, copies: None, size: (50., 30.), problem: None };
        choice.guess();
        Ok(choice)
    }

    fn guess(&mut self) {
        (self.barcode, self.copies) = starter::guesses(&self.source.headers);
        self.keep = self.source.headers.iter().map(|h| !h.trim().is_empty() && Some(h) != self.copies.as_ref()).collect();
        self.problem = None;
    }

    /// Takes over a sheet of the file, with the columns that look like a code and a quantity.
    fn take(&mut self, sheet: usize) {
        match data::load(&self.path, sheet) {
            Ok(source) => {
                (self.sheet, self.source) = (sheet, source);
                self.guess();
            }
            Err(e) => self.problem = Some(format!("This sheet could not be read: {e}")),
        }
    }

    fn chosen(&self) -> Vec<String> {
        self.source.headers.iter().zip(&self.keep).filter(|(_, on)| **on).map(|(h, _)| h.clone()).collect()
    }
}

impl SheetWindow {
    pub fn new() -> Self {
        Self { open: None }
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn start(&mut self, path: PathBuf) -> Result<(), String> {
        self.open = Some(Choice::new(path)?);
        Ok(())
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Option<FromSheet> {
        let choice = self.open.as_mut()?;
        let pal = theme::palette(ctx);
        let (mut go, mut cancel, mut sheet) = (false, false, choice.sheet);
        let modal = egui::Modal::new(egui::Id::new("from-sheet")).show(ctx, |ui| {
            ui.set_width(560.);
            ui.heading("Labels from a spreadsheet");
            let name = choice.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let rows = choice.source.count();
            ui.label(RichText::new(format!("{name} · {rows} row{} · one label for each", if rows == 1 { "" } else { "s" })).color(pal.muted));
            egui::ScrollArea::vertical().max_height((ctx.screen_rect().height() - 220.).max(200.)).show(ui, |ui| {
                if choice.sheets.len() > 1 {
                    section(ui, "Sheet");
                    ui.horizontal_wrapped(|ui| {
                        for (i, name) in choice.sheets.iter().enumerate() {
                            if ui.selectable_label(sheet == i, name).clicked() {
                                sheet = i;
                            }
                        }
                    });
                }
                section(ui, "Columns to print");
                ui.horizontal_wrapped(|ui| {
                    for (header, on) in choice.source.headers.iter().zip(&mut choice.keep) {
                        let sample = choice.source.headers.iter().position(|h| h == header).and_then(|c| choice.source.rows.first().and_then(|r| r.get(c))).cloned().unwrap_or_default();
                        theme::checkbox(ui, on, header).on_hover_text(if sample.is_empty() { "Empty in the first row".to_string() } else { format!("First row: {sample}") });
                    }
                });
                section(ui, "Print as a barcode");
                let chosen = choice.chosen();
                if choice.barcode.as_ref().is_some_and(|b| !chosen.contains(b)) {
                    choice.barcode = None;
                }
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut choice.barcode, None, "None");
                    for header in &chosen {
                        ui.selectable_value(&mut choice.barcode, Some(header.clone()), header);
                    }
                });
                section(ui, "How many of each");
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut choice.copies, None, "One");
                    for header in &choice.source.headers {
                        ui.selectable_value(&mut choice.copies, Some(header.clone()), header).on_hover_text("This column holds the number. Blank or 0 skips the row");
                    }
                });
                section(ui, "Label size");
                ui.horizontal_wrapped(|ui| {
                    for (w, h) in SIZES {
                        let on = (choice.size.0 - w).abs() < 0.05 && (choice.size.1 - h).abs() < 0.05;
                        if ui.selectable_label(on, crate::units::stock(w, h)).clicked() {
                            choice.size = (w, h);
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.add(theme::length_value(&mut choice.size.0, 8.0..=310.).speed(0.5));
                    ui.label("×");
                    ui.add(theme::length_value(&mut choice.size.1, 8.0..=1000.).speed(0.5));
                    ui.add_space(8.);
                    theme::unit_switch(ui);
                });
            });
            if let Some(problem) = &choice.problem {
                ui.colored_label(pal.danger, problem);
            }
            ui.add_space(10.);
            ui.horizontal(|ui| {
                ui.add_enabled_ui(choice.keep.contains(&true), |ui| {
                    go = theme::primary_button(ui, Some("plus"), "Make the labels").clicked();
                });
                cancel = theme::secondary_button(ui, None, "Cancel").clicked();
            });
        });
        if sheet != choice.sheet {
            choice.take(sheet);
        }
        if go {
            let mut choice = self.open.take()?;
            let keep = choice.chosen();
            if let Err(e) = starter::keep_columns(&mut choice.source, &keep, choice.copies.as_deref()) {
                choice.problem = Some(e);
                self.open = Some(choice);
                return None;
            }
            return Some(FromSheet { path: choice.path, sheets: choice.sheets, sheet: choice.sheet, source: choice.source, barcode: choice.barcode, copies: choice.copies, size: choice.size });
        }
        if cancel || modal.should_close() {
            self.open = None;
        }
        None
    }
}
