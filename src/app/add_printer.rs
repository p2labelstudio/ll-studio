//! "Add printer": printers reached without a Windows queue or driver.
use super::theme;
use eframe::egui::{self, RichText};
use crate::print::direct::{self, Found};
use std::sync::mpsc::{channel, Receiver};

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Network,
    Usb,
    Serial,
    Bluetooth,
    Ipp,
}

pub struct AddPrinter {
    pub open: bool,
    tab: Tab,
    host: String,
    port: String,
    ipp: String,
    baud: String,
    name: String,
    found: Vec<Found>,
    scanning: Option<Receiver<Result<Vec<Found>, String>>>,
    message: Option<(String, bool)>,
}

impl AddPrinter {
    pub fn new() -> Self {
        Self {
            open: false,
            tab: Tab::Network,
            host: String::new(),
            port: "9100".into(),
            ipp: String::new(),
            baud: "9600".into(),
            name: String::new(),
            found: Vec::new(),
            scanning: None,
            message: None,
        }
    }

    fn scan(&mut self, ctx: &egui::Context) {
        let tab = self.tab;
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = match tab {
                Tab::Usb => Ok(direct::discover_local()
                    .into_iter()
                    .filter(|f| f.address.starts_with("usb://"))
                    .collect()),
                Tab::Serial => Ok(direct::discover_local()
                    .into_iter()
                    .filter(|f| f.address.starts_with("com://"))
                    .collect()),
                Tab::Bluetooth => crate::print::ble::scan(6),
                Tab::Ipp => Ok(crate::print::ipp::discover(4)),
                Tab::Network => Ok(Vec::new()),
            };
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.found.clear();
        self.message = None;
        self.scanning = Some(rx);
    }

    fn add(&mut self, name: &str, address: &str) -> Option<String> {
        match direct::add(name, address) {
            Ok(name) => {
                self.message = Some((format!("Added {name}"), false));
                Some(name)
            }
            Err(e) => {
                self.message = Some((e, true));
                None
            }
        }
    }

    /// Shows the window; returns the name of a printer just added.
    pub fn show(&mut self, ctx: &egui::Context) -> Option<String> {
        if !self.open {
            return None;
        }
        if let Some(rx) = &self.scanning {
            if let Ok(result) = rx.try_recv() {
                self.scanning = None;
                match result {
                    Ok(list) => {
                        if list.is_empty() {
                            self.message = Some((
                                "Nothing found. Check the printer is on, connected and close by."
                                    .into(),
                                true,
                            ));
                        }
                        self.found = list;
                    }
                    Err(e) => self.message = Some((e, true)),
                }
            }
        }
        let pal = theme::palette(ctx);
        let mut added = None;
        let mut open = self.open;
        egui::Window::new("Add a printer")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(460.)
            .anchor(egui::Align2::CENTER_CENTER, [0., 0.])
            .show(ctx, |ui| {
                ui.label(RichText::new("Printers reached directly: no Windows driver or printer setup needed.").color(pal.muted));
                ui.add_space(6.);
                ui.horizontal_wrapped(|ui| {
                    for (tab, label, tip) in [
                        (Tab::Network, "Network", "Label printers on the network (raw port 9100)"),
                        (Tab::Usb, "USB", "USB printers, without their driver"),
                        (Tab::Serial, "Serial / COM", "COM ports, including paired Bluetooth printers"),
                        (Tab::Bluetooth, "Bluetooth LE", "Label makers found by scanning, no pairing"),
                        (Tab::Ipp, "AirPrint / IPP", "Network printers that support AirPrint or IPP Everywhere"),
                    ] {
                        if ui.selectable_label(self.tab == tab, label).on_hover_text(tip).clicked() && self.tab != tab {
                            self.tab = tab;
                            self.found.clear();
                            self.message = None;
                            if matches!(tab, Tab::Usb | Tab::Serial) {
                                self.scan(ui.ctx());
                            }
                        }
                    }
                });
                ui.separator();
                match self.tab {
                    Tab::Network => {
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut self.host).hint_text(theme::hint(ui, "IP address, e.g. 192.168.1.50")).desired_width(260.));
                            ui.add(egui::TextEdit::singleline(&mut self.port).hint_text(theme::hint(ui, "Port")).desired_width(60.)).on_hover_text("Usually 9100");
                        });
                        ui.add(egui::TextEdit::singleline(&mut self.name).hint_text(theme::hint(ui, "Name (optional)")).desired_width(330.));
                        let ok = !self.host.trim().is_empty();
                        if ui.add_enabled(ok, egui::Button::new("Add network printer")).on_hover_text("Sends jobs to this address on port 9100").clicked() {
                            let address = format!("tcp://{}:{}", self.host.trim(), self.port.trim());
                            let name = if self.name.trim().is_empty() { format!("Printer at {}", self.host.trim()) } else { self.name.clone() };
                            added = self.add(&name, &address);
                        }
                    }
                    Tab::Ipp => {
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut self.ipp).hint_text(theme::hint(ui, "ipp://printer-address/ipp/print")).desired_width(330.));
                            let ok = !self.ipp.trim().is_empty();
                            if ui.add_enabled(ok, egui::Button::new("Add")).on_hover_text("Add this IPP address").clicked() {
                                match crate::print::ipp::Target::parse(&self.ipp) {
                                    Ok(t) => added = self.add(&format!("IPP printer at {}", t.host), &t.uri()),
                                    Err(e) => self.message = Some((e, true)),
                                }
                            }
                        });
                        self.scan_button(ui, "Find AirPrint / IPP printers");
                    }
                    Tab::Usb => self.scan_button(ui, "Look again"),
                    Tab::Serial => {
                        ui.horizontal(|ui| {
                            ui.label("Speed");
                            ui.add(egui::TextEdit::singleline(&mut self.baud).desired_width(70.)).on_hover_text("Baud rate; 9600 or 115200 for most printers. Bluetooth serial ignores it.");
                        });
                        self.scan_button(ui, "Look again");
                    }
                    Tab::Bluetooth => self.scan_button(ui, "Scan for Bluetooth LE printers"),
                }
                if self.scanning.is_some() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new("Looking…").color(pal.muted));
                    });
                }
                let found = self.found.clone();
                egui::ScrollArea::vertical().max_height(260.).show(ui, |ui| {
                    for f in &found {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(&f.name).strong());
                                ui.label(RichText::new(&f.detail).color(pal.muted).small());
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if theme::secondary_button(ui, Some("plus"), "Add").on_hover_text(f.address.clone()).clicked() {
                                    let address = if f.address.starts_with("com://") {
                                        let port = f.address.trim_start_matches("com://").split('?').next().unwrap_or("");
                                        format!("com://{port}?baud={}", self.baud.trim())
                                    } else {
                                        f.address.clone()
                                    };
                                    added = self.add(&f.name, &address);
                                }
                            });
                        });
                        ui.separator();
                    }
                });
                if let Some((text, error)) = &self.message {
                    ui.label(RichText::new(text).color(if *error { pal.danger } else { pal.success }));
                }
            });
        self.open = open && added.is_none();
        added
    }

    fn scan_button(&mut self, ui: &mut egui::Ui, label: &str) {
        if ui
            .add_enabled(self.scanning.is_none(), egui::Button::new(label))
            .on_hover_text("Search again")
            .clicked()
        {
            self.scan(ui.ctx());
        }
    }
}
