//! Desktop privacy choices, first-run guide and optional feedback.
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
    account: String,
    queue: Option<mpsc::SyncSender<serde_json::Value>>,
    enabled: Arc<std::sync::atomic::AtomicBool>,
    pub guide: Option<usize>,
    shown_step: Option<usize>,
    opened: bool,
    /// The feedback card's two answers, an optional email, and its state.
    better: String,
    wanted: String,
    email: String,
    feedback: Option<mpsc::Receiver<Result<(), String>>>,
    thanks: bool,
    /// The card was put away for this run.
    hidden: bool,
}

const PLATFORM: &str = if cfg!(windows) {
    "windows"
} else if cfg!(target_os = "macos") {
    "macos"
} else {
    "linux"
};

// Record only a bit. The original panic handler still owns the diagnostic.
static REPORT_PANICS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

impl Usage {
    pub fn new(official: bool, edition: &'static str) -> Self {
        Self {
            t: Telemetry::load(),
            official,
            edition,
            account: String::new(),
            queue: None,
            enabled: Arc::default(),
            guide: None,
            shown_step: None,
            opened: false,
            better: String::new(),
            wanted: String::new(),
            email: String::new(),
            feedback: None,
            thanks: false,
            hidden: false,
        }
    }

    pub fn start(&mut self, email: &str) {
        self.account = email.to_owned();
        if !cfg!(any(test, debug_assertions)) {
            let mark = crate::paths::local_data_or_temp().join(if self.official {
                "official-panic"
            } else {
                "community-panic"
            });
            if std::fs::remove_file(&mark).is_ok() {
                self.event("app_crashed", "", 0);
            }
            REPORT_PANICS.store(
                self.t.sharing(self.official),
                std::sync::atomic::Ordering::Release,
            );
            static HOOK: std::sync::Once = std::sync::Once::new();
            HOOK.call_once(|| {
                let previous = std::panic::take_hook();
                std::panic::set_hook(Box::new(move |info| {
                    if REPORT_PANICS.load(std::sync::atomic::Ordering::Acquire) {
                        let _ = std::fs::write(&mark, b"1");
                    }
                    previous(info);
                }));
            });
        }
        if !self.t.guide_done && !cfg!(test) {
            self.guide = Some(0);
        }
        if !cfg!(test) {
            self.t.save();
        }
        self.opened();
    }

    fn opened(&mut self) {
        if !self.opened && self.t.sharing(self.official) {
            self.opened = true;
            self.event("app_opened", "", 0);
        }
    }

    pub fn account(&mut self, email: &str) {
        if self.account == email {
            return;
        }
        if !self.account.is_empty() {
            self.event("signed_out", "", 0);
        }
        self.account = email.to_owned();
        if !email.is_empty() {
            self.event("signed_in", "", 0);
        }
    }

    fn sharing(&mut self, on: bool) {
        self.t.set_sharing(self.official, on);
        REPORT_PANICS.store(on, std::sync::atomic::Ordering::Release);
        self.t.save();
        if !on {
            self.enabled
                .store(false, std::sync::atomic::Ordering::Release);
            self.queue = None;
        }
        self.opened();
    }

    pub fn event(&mut self, name: &str, detail: &str, count: u64) {
        if name == "printed" {
            self.t.prints += 1;
            self.t.save();
        }
        let client = crate::analytics::Client {
            official: self.official,
            platform: PLATFORM,
            email: &self.account,
        };
        let Some(request) = client
            .event(&self.t, name, detail, count)
            .and_then(crate::analytics::requests)
        else {
            return;
        };
        // A bounded, sleeping worker never holds the sync lock or retries offline.
        if self.queue.is_none() {
            let (tx, rx) = mpsc::sync_channel::<serde_json::Value>(32);
            self.enabled = Arc::new(std::sync::atomic::AtomicBool::new(true));
            let enabled = self.enabled.clone();
            std::thread::spawn(move || {
                let agent = UreqHttp::agent(6);
                for item in rx {
                    for route in ["identify", "events"] {
                        if !enabled.load(std::sync::atomic::Ordering::Acquire) {
                            return;
                        }
                        let Some(body) = item.get(route) else {
                            continue;
                        };
                        let url = format!(
                            "{}/api/v1/track/{route}",
                            item["base"].as_str().unwrap_or_default()
                        );
                        let _ = agent
                            .post(&url)
                            .header("Content-Type", "application/json")
                            .header("x-tracking-key", item["key"].as_str().unwrap_or_default())
                            .send(body.to_string().as_bytes());
                    }
                }
            });
            self.queue = Some(tx);
        }
        if let Some(tx) = &self.queue {
            let _ = tx.try_send(request);
        }
    }

    pub fn restart_guide(&mut self) {
        self.guide = Some(0);
        self.shown_step = None;
    }

    pub fn show_guide(&mut self, ctx: &egui::Context) {
        let Some(i) = self.guide else { return };
        if !self.official && self.t.community_analytics.is_none() {
            return;
        }
        let steps = [
            ("Choose a printer", "Open Print and choose a printer on this PC or another device. You can design a label before connecting a printer."),
            ("Make your first label", "Choose New, then pick the size printed on your roll. Add text or a barcode and save the label to Templates."),
            ("Print one copy", "Open Print. Check the printer name, size and preview. Set copies to 1 and print a test before starting a batch."),
            ("Use another device", "Sign in with the same account on both devices. In Templates, turn on cloud storage for the label. Save to send changes, or choose Sync to check now."),
        ];
        if self.shown_step != Some(i) {
            self.shown_step = Some(i);
            self.event("guide_step", "", i as u64 + 1);
        }
        let (title, body) = steps[i];
        let mut finish = ctx.input(|i| i.key_pressed(egui::Key::Escape)).then_some("guide_skipped");
        egui::Modal::new(egui::Id::new("first-label-guide")).show(ctx, |ui| {
            ui.set_width(390_f32.min(ctx.screen_rect().width() - 60.));
            ui.label(
                RichText::new(format!("Getting started   ·   {} of 4", i + 1))
                    .color(theme::palette(ctx).muted),
            );
            ui.add_space(6.);
            ui.heading(title);
            ui.add_space(4.);
            ui.label(body);
            ui.add_space(16.);
            ui.horizontal(|ui| {
                if ui.button("Skip guide").clicked() {
                    finish = Some("guide_skipped");
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::primary_button(ui, None, if i == 3 { "Finish" } else { "Next" })
                        .clicked()
                    {
                        if i == 3 {
                            finish = Some("guide_finished");
                        } else {
                            self.guide = Some(i + 1);
                        }
                    }
                    if i > 0 && ui.button("Back").clicked() {
                        self.guide = Some(i - 1);
                    }
                });
            });
        });
        if let Some(action) = finish {
            self.event(action, "", i as u64 + 1);
            self.guide = None;
            self.t.guide_done = true;
            self.t.save();
        }
    }

    /// The switch, for the account panel.
    pub fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let pal = theme::palette(ui.ctx());
        ui.label(RichText::new("Privacy").strong());
        let mut on = self.t.sharing(self.official);
        if ui
            .checkbox(&mut on, "Share app usage with Lumevo")
            .changed()
        {
            self.sharing(on);
        }
        ui.label(
            RichText::new("Lumevo uses your email when signed in to connect activity across devices and the website. Includes feature use, printer types, counts and error categories. Excludes labels, files and printer addresses.")
                .small()
                .color(pal.muted),
        );
    }

    /// The community edition's one-time question, and the feedback card when it is due.
    pub fn windows(&mut self, ctx: &egui::Context, cloud: &Arc<Mutex<Cloud>>) {
        if !cfg!(test) && !self.official && self.t.community_analytics.is_none() {
            self.ask_consent(ctx);
            return;
        }
        if self.guide.is_none() {
            self.feedback_card(ctx, cloud);
        }
    }

    fn ask_consent(&mut self, ctx: &egui::Context) {
        let pal = theme::palette(ctx);
        egui::Window::new("Help make LL Studio better?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0., 0.])
            .show(ctx, |ui| {
                ui.set_max_width(420.);
                ui.label("Share app activity with Lumevo to help us improve LL Studio?");
                ui.add_space(4.);
                for line in [
                    "Features used, guide steps, imports, sync failures and updates",
                    "Printer types and label counts, app version and platform",
                    "Your email when signed in, to match usage across apps and our website",
                ] {
                    ui.label(format!("•  {line}"));
                }
                ui.add_space(4.);
                ui.label(RichText::new("No label contents, file values, passwords or printer addresses. Change this in Profile › Account at any time.").color(pal.muted));
                ui.add_space(8.);
                ui.horizontal(|ui| {
                    if theme::primary_button(ui, None, "Yes, share usage data").clicked() {
                        self.sharing(true);
                    }
                    if ui.button("No thanks").clicked() {
                        self.sharing(false);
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
                ui.label(
                    RichText::new("Two quick questions. A sentence is plenty.").color(pal.muted),
                );
                ui.add_space(4.);
                ui.label("What could be better?");
                ui.add(
                    egui::TextEdit::multiline(&mut self.better)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY),
                );
                ui.label("What feature would you like next?");
                ui.add(
                    egui::TextEdit::multiline(&mut self.wanted)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.email)
                        .hint_text(theme::hint(ui, "Your email, if you'd like a reply (optional)"))
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(4.);
                ui.horizontal(|ui| {
                    let ready = (!self.better.trim().is_empty() || !self.wanted.trim().is_empty())
                        && self.feedback.is_none();
                    if ui.add_enabled(ready, egui::Button::new("Send")).clicked() {
                        let (tx, rx) = mpsc::channel();
                        let (cloud, ctx) = (cloud.clone(), ui.ctx().clone());
                        let (install, edition) =
                            (self.t.install_id.clone(), self.edition.to_lowercase());
                        let (better, wanted, email) = (
                            self.better.trim().to_string(),
                            self.wanted.trim().to_string(),
                            self.email.trim().to_string(),
                        );
                        std::thread::spawn(move || {
                            let site =
                                site_url(cloud.lock().unwrap_or_else(|e| e.into_inner()).service());
                            let _ = tx.send(telemetry::send_feedback(
                                &UreqHttp, &site, &install, &edition, &better, &wanted, &email,
                            ));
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
