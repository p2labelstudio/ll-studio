//! The desktop side of src/telemetry.rs: the daily usage report, the community edition's
//! "share usage data?" question, the switch in the account panel, and the feedback card.
use super::theme;
use crate::sync::{site_url, Cloud, UreqHttp};
use crate::telemetry::{self, Telemetry};
use eframe::egui::{self, RichText};
use std::sync::{mpsc, Arc, Mutex};

pub struct Usage {
    pub t: Telemetry,
    /// The official editions share by default (said in the privacy policy, switch in the panel).
    official: bool,
    edition: &'static str,
    sending: Option<mpsc::Receiver<bool>>,
    /// The feedback card's two answers, an optional email, and its state.
    better: String,
    wanted: String,
    email: String,
    feedback: Option<mpsc::Receiver<Result<(), String>>>,
    thanks: bool,
    /// The card was put away for this run.
    hidden: bool,
}

const PLATFORM: &str = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "macos" } else { "linux" };

impl Usage {
    pub fn new(official: bool, edition: &'static str) -> Self {
        Self {
            t: Telemetry::load(),
            official,
            edition,
            sending: None,
            better: String::new(),
            wanted: String::new(),
            email: String::new(),
            feedback: None,
            thanks: false,
            hidden: false,
        }
    }

    pub fn count(&mut self, what: &str) {
        self.t.count(what);
        self.t.save();
    }

    pub fn printer(&mut self, kind: &str) {
        self.t.printer(kind);
        self.t.save();
    }

    /// Sends the day's report in the background when one is due.
    pub fn tick(&mut self, ctx: &egui::Context, cloud: &Arc<Mutex<Cloud>>) {
        if let Some(rx) = &self.sending {
            if let Ok(ok) = rx.try_recv() {
                self.sending = None;
                if ok {
                    self.t.sent();
                    self.t.save();
                }
            }
            return;
        }
        let edition = self.edition.to_lowercase();
        let Some(mut report) = self.t.due(self.official, &edition, PLATFORM, env!("CARGO_PKG_VERSION")) else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        let (cloud, ctx, official) = (cloud.clone(), ctx.clone(), self.official);
        std::thread::spawn(move || {
            let (site, token) = {
                let c = cloud.lock().unwrap_or_else(|e| e.into_inner());
                (site_url(c.service()), c.session_token().map(str::to_string))
            };
            // An official app's session gets its rough location (country, city) on the account.
            if let (true, Some(token)) = (official, token) {
                report["token"] = token.into();
            }
            let _ = tx.send(telemetry::send(&UreqHttp, &site, &report).is_ok());
            ctx.request_repaint();
        });
        self.sending = Some(rx);
    }

    /// The switch, for the account panel.
    pub fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let pal = theme::palette(ui.ctx());
        ui.label(RichText::new("Privacy").strong());
        let mut on = self.t.sharing(self.official);
        if ui.checkbox(&mut on, "Share anonymous usage data").changed() {
            self.t.consent = Some(on);
            self.t.save();
        }
        ui.label(
            RichText::new("Which features are used, printer types, platform and version, and the country and city from your connection. Never your labels, files or account details. It helps us decide what to improve.")
                .small()
                .color(pal.muted),
        );
    }

    /// The community edition's one-time question, and the feedback card when it is due.
    pub fn windows(&mut self, ctx: &egui::Context, cloud: &Arc<Mutex<Cloud>>) {
        if !self.official && self.t.consent.is_none() {
            self.ask_consent(ctx);
            return;
        }
        self.feedback_card(ctx, cloud);
    }

    fn ask_consent(&mut self, ctx: &egui::Context) {
        let pal = theme::palette(ctx);
        egui::Window::new("Help make LL Studio better?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0., 0.])
            .show(ctx, |ui| {
                ui.set_max_width(420.);
                ui.label("May LL Studio send anonymous usage data once a day?");
                ui.add_space(4.);
                for line in [
                    "Which features you use and how often (printing, printing from data, barcodes, imports)",
                    "The kinds of printers (TSPL, ZPL, Windows driver…) and how many",
                    "Your platform, app version, and the country and city from your connection",
                ] {
                    ui.label(format!("•  {line}"));
                }
                ui.add_space(4.);
                ui.label(RichText::new("Never your labels, data files, names or account details. You can change this any time in the account panel.").color(pal.muted));
                ui.add_space(8.);
                ui.horizontal(|ui| {
                    if theme::primary_button(ui, None, "Yes, share usage data").clicked() {
                        self.t.consent = Some(true);
                        self.t.save();
                    }
                    if ui.button("No thanks").clicked() {
                        self.t.consent = Some(false);
                        self.t.save();
                    }
                });
            });
    }

    fn feedback_card(&mut self, ctx: &egui::Context, cloud: &Arc<Mutex<Cloud>>) {
        if let Some(rx) = &self.feedback {
            if let Ok(r) = rx.try_recv() {
                self.feedback = None;
                if r.is_ok() {
                    self.thanks = true;
                    self.t.feedback_finished();
                    self.t.save();
                }
            }
        }
        if self.hidden || !(self.thanks || self.t.feedback_due()) {
            return;
        }
        let pal = theme::palette(ctx);
        egui::Window::new("How's LL Studio working for you?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::RIGHT_BOTTOM, [-16., -16.])
            .show(ctx, |ui| {
                ui.set_max_width(380.);
                if self.thanks {
                    ui.label("Thank you! We read every answer.");
                    if ui.button("Close").clicked() {
                        self.hidden = true;
                    }
                    return;
                }
                ui.label(RichText::new("Two quick questions. A sentence is plenty.").color(pal.muted));
                ui.add_space(4.);
                ui.label("What could be better?");
                ui.add(egui::TextEdit::multiline(&mut self.better).desired_rows(2).desired_width(f32::INFINITY));
                ui.label("What feature would you like next?");
                ui.add(egui::TextEdit::multiline(&mut self.wanted).desired_rows(2).desired_width(f32::INFINITY));
                ui.add(egui::TextEdit::singleline(&mut self.email).hint_text("Your email, if you'd like a reply (optional)").desired_width(f32::INFINITY));
                ui.add_space(4.);
                ui.horizontal(|ui| {
                    let ready = (!self.better.trim().is_empty() || !self.wanted.trim().is_empty()) && self.feedback.is_none();
                    if ui.add_enabled(ready, egui::Button::new("Send")).clicked() {
                        let (tx, rx) = mpsc::channel();
                        let (cloud, ctx) = (cloud.clone(), ui.ctx().clone());
                        let (install, edition) = (self.t.install_id.clone(), self.edition.to_lowercase());
                        let (better, wanted, email) = (self.better.trim().to_string(), self.wanted.trim().to_string(), self.email.trim().to_string());
                        std::thread::spawn(move || {
                            let site = site_url(cloud.lock().unwrap_or_else(|e| e.into_inner()).service());
                            let _ = tx.send(telemetry::send_feedback(&UreqHttp, &site, &install, &edition, &better, &wanted, &email));
                            ctx.request_repaint();
                        });
                        self.feedback = Some(rx);
                    }
                    if ui.button("Later").clicked() {
                        self.t.feedback_later();
                        self.t.save();
                        self.hidden = true;
                    }
                    if ui.link("Don't ask again").clicked() {
                        self.t.feedback_finished();
                        self.t.save();
                        self.hidden = true;
                    }
                });
            });
    }
}
