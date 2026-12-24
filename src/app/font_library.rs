//! The font library window: open-licence fonts from the sync service, added with one
//! click, plus font files the user brings. Downloads run off the UI thread.
use eframe::egui;
use crate::fontlib::{self, Installed, LibraryFont};
use std::sync::mpsc::{channel, Receiver, Sender};

enum Done {
    Catalogue(Result<Vec<LibraryFont>, String>),
    Installed(String, Result<(), String>),
}

pub struct FontLibrary {
    pub open: bool,
    fonts: Vec<LibraryFont>,
    mine: Vec<Installed>,
    busy: Vec<String>,
    loading: bool,
    error: Option<String>,
    group: String,
    tx: Sender<Done>,
    rx: Receiver<Done>,
}

impl Default for FontLibrary {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self {
            open: false,
            fonts: Vec::new(),
            mine: Vec::new(),
            busy: Vec::new(),
            loading: false,
            error: None,
            group: "All".into(),
            tx,
            rx,
        }
    }
}

impl FontLibrary {
    fn load(&mut self, ctx: &egui::Context, server: &str) {
        self.mine = fontlib::installed();
        self.loading = true;
        let (tx, ctx, server) = (self.tx.clone(), ctx.clone(), server.to_string());
        std::thread::spawn(move || {
            let _ = tx.send(Done::Catalogue(fontlib::catalogue(&crate::sync::UreqHttp, &server)));
            ctx.request_repaint();
        });
    }

    fn install(&mut self, ctx: &egui::Context, font: LibraryFont) {
        self.busy.push(font.family.clone());
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let result = fontlib::install(&crate::sync::UreqHttp, &font);
            let _ = tx.send(Done::Installed(font.family, result));
            ctx.request_repaint();
        });
    }

    /// Shows the window when open; `server` is the one in use. Returns a message for the status bar.
    pub fn show(&mut self, ctx: &egui::Context, server: impl Fn() -> String) -> Option<(String, bool)> {
        if !self.open {
            return None;
        }
        if self.fonts.is_empty() && !self.loading && self.error.is_none() {
            self.load(ctx, &server());
        }
        let mut say = None;
        while let Ok(done) = self.rx.try_recv() {
            match done {
                Done::Catalogue(result) => {
                    self.loading = false;
                    match result {
                        Ok(fonts) => (self.fonts, self.error) = (fonts, None),
                        Err(e) => self.error = Some(e),
                    }
                }
                Done::Installed(family, result) => {
                    self.busy.retain(|f| *f != family);
                    say = Some(match result {
                        Ok(()) => (
                            format!("{family} added; choose it in a text's Font list"),
                            false,
                        ),
                        Err(e) => (e, true),
                    });
                    self.mine = fontlib::installed();
                    for f in &mut self.fonts {
                        f.installed = f
                            .files
                            .iter()
                            .all(|file| crate::fonts::user_dir().join(&file.file).exists());
                    }
                }
            }
        }
        let mut open = self.open;
        egui::Window::new("Font library")
            .open(&mut open)
            .default_width(420.)
            .default_height(520.)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label("Add a font and it can be chosen for any text on your labels.");
                ui.horizontal(|ui| {
                    if ui.button("Add a font file (.ttf, .otf)…").clicked() {
                        if let Some(path) = rfd::FileDialog::new().add_filter("Fonts", &["ttf", "otf"]).pick_file() {
                            say = Some(match fontlib::import(&path) {
                                Ok(family) => (format!("{family} added"), false),
                                Err(e) => (e, true),
                            });
                            self.mine = fontlib::installed();
                        }
                    }
                    if ui.button("Refresh").clicked() {
                        self.error = None;
                        self.load(ui.ctx(), &server());
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    if !self.mine.is_empty() {
                        ui.strong("On this PC");
                        let mut remove = None;
                        for f in &self.mine {
                            ui.horizontal(|ui| {
                                ui.label(&f.family);
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("Remove").clicked() {
                                        remove = Some(f.family.clone());
                                    }
                                });
                            });
                        }
                        if let Some(family) = remove {
                            if let Err(e) = fontlib::remove(&family) {
                                say = Some((e, true));
                            }
                            self.mine = fontlib::installed();
                            for f in &mut self.fonts {
                                if f.family == family {
                                    f.installed = false;
                                }
                            }
                        }
                        ui.separator();
                    }
                    ui.strong("Library");
                    let mut groups = vec!["All".to_string()];
                    for f in &self.fonts {
                        if !groups.contains(&f.group) {
                            groups.push(f.group.clone());
                        }
                    }
                    ui.horizontal_wrapped(|ui| {
                        for g in &groups {
                            if ui.selectable_label(self.group == *g, g).clicked() {
                                self.group = g.clone();
                            }
                        }
                    });
                    if let Some(e) = &self.error {
                        ui.colored_label(ui.visuals().error_fg_color, e);
                    } else if self.loading {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Loading the library…");
                        });
                    }
                    let mut add = None;
                    for f in self.fonts.iter().filter(|f| self.group == "All" || f.group == self.group) {
                        ui.horizontal(|ui| {
                            ui.label(&f.family);
                            let kb: u64 = f.files.iter().map(|x| x.size).sum::<u64>() / 1024;
                            ui.weak(format!("{} · {}", f.group, if kb >= 1024 { format!("{:.1} MB", kb as f32 / 1024.) } else { format!("{kb} KB") }));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if self.busy.contains(&f.family) {
                                    ui.spinner();
                                } else if f.installed {
                                    ui.weak("Added");
                                } else if ui.button("Add").clicked() {
                                    add = Some(f.clone());
                                }
                            });
                        });
                    }
                    if let Some(f) = add {
                        self.install(ui.ctx(), f);
                    }
                    ui.add_space(8.);
                    ui.weak("Library fonts are open-licence fonts from Google Fonts (SIL Open Font License or Apache License).");
                });
            });
        self.open = open;
        say
    }
}
