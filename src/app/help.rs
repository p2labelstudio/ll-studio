//! Help on F1: short guides for this app, as the phone has them, and the keys.
use super::theme::{self, section};
use eframe::egui::{self, RichText};

struct Guide {
    icon: &'static str,
    title: &'static str,
    steps: &'static [&'static str],
}

const GUIDES: &[Guide] = &[
    Guide { icon: "file-plus", title: "Your first label", steps: &[
        "Click New at the top left. Pick a size, or type your own and click Create.",
        "Click Text or Barcode on the left. Drag the object into place, and pull its corners to resize it.",
        "Its words, font and size are under Properties on the right.",
        "Click the save icon and give the label a name. It is then under Templates.",
    ] },
    Guide { icon: "printer", title: "Printing", steps: &[
        "Open the Print tab and choose a printer. Click + to add one by network address, USB, serial port or Bluetooth.",
        "Set the copies and click Print. Ctrl+P twice does the same.",
        "The first time, print one label. If it sits a little off, change Paper and position; under Printer setup is an alignment sheet with a ruler.",
        "Zebra printers understand ZPL, most others TSPL. The app chooses by the printer's name; change it under Printer setup if the print is garbled.",
    ] },
    Guide { icon: "table", title: "Labels from a spreadsheet", steps: &[
        "Click New, then Labels from Excel. The first row of the sheet holds the names of the columns.",
        "Tick the columns to print, choose the one for the barcode, and the one that says how many of each.",
        "Look through the labels with the arrows at the bottom. Ctrl+F finds one.",
        "Print this record, a range, the ticked ones or all. A record that cannot print is named before anything goes out.",
    ] },
    Guide { icon: "hash", title: "Serial numbers", steps: &[
        "Click New, then Serial labels. Or add a text or a barcode and click Serial under its content.",
        "Under Properties, set where it starts, how it goes up, how many digits it has and what stands before and after it.",
        "Set how many labels to make under Print.",
    ] },
    Guide { icon: "truck", title: "Shipping labels from a PDF", steps: &[
        "Click New, then Shipping label, and choose the PDF from Amazon, Flipkart, Meesho or another shop.",
        "The app finds the label on the page. Drag the frame if it chose the wrong part.",
        "Choose the size of your roll and open it as a label.",
    ] },
    Guide { icon: "cloud", title: "On your other devices", steps: &[
        "Sign in with the same account on each PC and phone (the person icon at the top right).",
        "New labels, printers and data files are then on all of them. The cloud button of a label under Templates keeps it on this PC.",
        "Your PC's printers are also in the phone app: a print from the phone comes out here while LL Studio is running.",
    ] },
];

const KEYS: &[(&str, &str)] = &[
    ("Ctrl+N, Ctrl+O, Ctrl+S", "New, open, save"),
    ("Ctrl+P twice", "Print"),
    ("Ctrl+Z, Ctrl+Y", "Undo, redo"),
    ("Ctrl+C, Ctrl+V, Ctrl+D", "Copy, paste, duplicate"),
    ("T, B, Q, I, R, L, D", "Add text, barcode, QR code, picture, shape, line, date"),
    ("Arrow keys", "Move the object; with Shift further"),
    ("Ctrl+G, Ctrl+Shift+G", "Group, ungroup"),
    ("Ctrl+0, Ctrl+1", "Whole label, real size"),
    ("Page Up, Page Down", "Previous and next record"),
    ("Ctrl+F", "Find a record"),
];

#[derive(Default)]
pub struct Help {
    pub open: bool,
    shown: usize,
}

impl Help {
    /// The window; true when the guided tour was asked for.
    pub fn show(&mut self, ctx: &egui::Context) -> bool {
        if !self.open {
            return false;
        }
        let pal = theme::palette(ctx);
        let mut tour = false;
        let modal = egui::Modal::new(egui::Id::new("help")).show(ctx, |ui| {
            ui.set_width(720.);
            ui.horizontal(|ui| {
                ui.add(theme::icon_image(ui, "circle-help", 20., pal.accent));
                ui.heading("Help");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::icon_button(ui, "x", "Close").clicked() {
                        self.open = false;
                    }
                });
            });
            ui.add_space(6.);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(220.);
                    let keys = ("keyboard", "Keys");
                    for (i, (icon, title)) in GUIDES.iter().map(|g| (g.icon, g.title)).chain([keys]).enumerate() {
                        let on = self.shown == i;
                        let color = if on { pal.accent } else { pal.text };
                        let button = egui::Button::image_and_text(theme::icon_image(ui, icon, 15., color), RichText::new(title).color(color)).fill(if on { pal.accent_soft } else { egui::Color32::TRANSPARENT }).stroke(egui::Stroke::NONE).min_size(egui::vec2(212., 30.));
                        if ui.add(button).clicked() {
                            self.shown = i;
                        }
                    }
                });
                ui.add_space(12.);
                ui.vertical(|ui| {
                    ui.set_width(450.);
                    ui.set_min_height(300.);
                    match GUIDES.get(self.shown) {
                        Some(guide) => {
                            section(ui, guide.title);
                            for (i, step) in guide.steps.iter().enumerate() {
                                ui.horizontal_top(|ui| {
                                    ui.label(RichText::new(format!("{}.", i + 1)).color(pal.accent).strong());
                                    ui.add(egui::Label::new(*step).wrap());
                                });
                                ui.add_space(4.);
                            }
                        }
                        None => {
                            section(ui, "Keys");
                            egui::Grid::new("keys").num_columns(2).spacing(egui::vec2(16., 6.)).show(ui, |ui| {
                                for (keys, what) in KEYS {
                                    ui.label(RichText::new(*keys).strong());
                                    ui.label(*what);
                                    ui.end_row();
                                }
                            });
                        }
                    }
                });
            });
            ui.separator();
            ui.horizontal(|ui| {
                tour = ui.button("Show me around").on_hover_text("A short walk through the real pages").clicked();
                ui.hyperlink_to("Guides on p2label.com", "https://p2label.com/docs");
                ui.hyperlink_to("Ask us", "mailto:support@p2label.com");
            });
        });
        if tour || modal.should_close() {
            self.open = false;
        }
        tour
    }
}
