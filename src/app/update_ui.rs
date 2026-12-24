//! "A new version is ready": checks for updates in the background (shortly after start,
//! then daily), shows a bar above the toolbar, downloads and installs on request, and
//! restarts the app when asked. Nothing happens in builds without an update source.
use super::theme;
use crate::update::{self, Release};
use eframe::egui;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

const FIRST_CHECK: Duration = Duration::from_secs(20);
const EVERY: Duration = Duration::from_secs(24 * 3600);

enum State {
    Idle,
    Checking,
    Current,
    Available(Release),
    Installing(String),
    Ready(String),
    Failed(String),
}

enum Done {
    Checked(Result<Option<Release>, String>),
    Installed(Result<String, String>),
}

pub struct Updates {
    pub outcome: Option<&'static str>,
    state: State,
    rx: Option<Receiver<Done>>,
    next_check: Instant,
    /// "Later" hides the bar for this version until the app starts again.
    hidden: Option<String>,
}

/// What the bar asks the app to do.
pub enum UpdateAction {
    Restart,
}

impl Updates {
    pub fn new() -> Self {
        Self { outcome: None, state: State::Idle, rx: None, next_check: Instant::now() + FIRST_CHECK, hidden: None }
    }

    fn background(&mut self, ctx: &egui::Context, work: impl FnOnce() -> Done + Send + 'static) {
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(work());
            ctx.request_repaint();
        });
        self.rx = Some(rx);
    }

    pub fn check_now(&mut self, ctx: &egui::Context) {
        self.hidden = None;
        if matches!(self.state, State::Installing(_) | State::Ready(_)) {
            return;
        }
        if update::store().is_some() {
            self.state = State::Current;
        } else if update::configured().is_none() {
            self.state = State::Failed("Updates are unavailable in this build. Install a published build to enable updates.".into());
        } else {
            self.state = State::Checking;
            self.next_check = Instant::now() + EVERY;
            if self.rx.is_none() {
                self.background(ctx, || Done::Checked(update::check()));
            }
        }
        ctx.request_repaint();
    }

    pub fn link(&mut self, ui: &mut egui::Ui) {
        let label = egui::RichText::new("Check for updates").color(theme::palette(ui.ctx()).accent).underline();
        if ui.link(label).on_hover_text(format!("LL Studio {}", update::VERSION)).clicked() {
            self.check_now(ui.ctx());
        }
    }

    fn poll(&mut self, ctx: &egui::Context) {
        if let Some(done) = self.rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.rx = None;
            self.outcome = Some(match &done {
                Done::Checked(Ok(Some(_))) => "available",
                Done::Checked(Ok(None)) => "current",
                Done::Installed(Ok(_)) => "installed",
                _ => "failed",
            });
            self.state = match done {
                // A failed daily check stays quiet (offline, server down): it tries again tomorrow.
                Done::Checked(Ok(Some(r))) => State::Available(r),
                Done::Checked(Ok(None)) if matches!(self.state, State::Checking) => State::Current,
                Done::Checked(Err(e)) if matches!(self.state, State::Checking) => State::Failed(e),
                Done::Checked(_) => State::Idle,
                Done::Installed(Ok(v)) => State::Ready(v),
                Done::Installed(Err(e)) => State::Failed(e),
            };
        }
        let idle = matches!(self.state, State::Idle | State::Current | State::Available(_));
        if cfg!(not(test)) && idle && self.rx.is_none() && Instant::now() >= self.next_check && update::configured().is_some() {
            self.next_check = Instant::now() + EVERY;
            self.background(ctx, || Done::Checked(update::check()));
        }
        if idle && self.rx.is_none() && update::configured().is_some() {
            ctx.request_repaint_after(self.next_check.saturating_duration_since(Instant::now()));
        }
    }

    /// The update bar (call before the toolbar so it sits on top).
    pub fn ui(&mut self, ctx: &egui::Context) -> Option<UpdateAction> {
        self.poll(ctx);
        let pal = theme::palette(ctx);
        let mut action = None;
        let mut install: Option<Release> = None;
        let visible = match &self.state {
            State::Idle => false,
            State::Available(r) => self.hidden.as_deref() != Some(r.version.as_str()),
            _ => true,
        };
        if !visible {
            return None;
        }
        egui::TopBottomPanel::top("update-bar")
            .frame(egui::Frame::new().fill(pal.raised).stroke(egui::Stroke::new(1.0_f32, pal.border)).inner_margin(egui::Margin::symmetric(12, 6)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| match &self.state {
                    State::Checking => {
                        ui.spinner();
                        ui.label("Checking for updates…");
                    }
                    State::Current => {
                        ui.label(match update::store() {
                            Some(store) => format!("LL Studio {}. {store} updates this copy by itself.", update::VERSION),
                            None => format!("LL Studio {} is up to date.", update::VERSION),
                        });
                        if theme::secondary_button(ui, None, "Close").clicked() {
                            self.state = State::Idle;
                        }
                    }
                    State::Available(r) => {
                        let text = ui.label(egui::RichText::new(format!("LL Studio {} is available", r.version)).strong());
                        if !r.notes.trim().is_empty() {
                            text.on_hover_text(r.notes.trim());
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if theme::secondary_button(ui, None, "Later").clicked() {
                                self.hidden = Some(r.version.clone());
                            }
                            if theme::primary_button(ui, Some("download"), "Update").clicked() {
                                install = Some(r.clone());
                            }
                            ui.add(egui::Label::new(egui::RichText::new(first_line(&r.notes)).color(pal.muted)).truncate());
                        });
                    }
                    State::Installing(v) => {
                        ui.spinner();
                        ui.label(format!("Downloading LL Studio {v}…"));
                    }
                    State::Ready(v) => {
                        ui.label(egui::RichText::new(format!("LL Studio {v} is installed.")).strong());
                        ui.label(egui::RichText::new("Restart to use it. Your open label is kept.").color(pal.muted));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if theme::primary_button(ui, None, "Restart now").clicked() {
                                action = Some(UpdateAction::Restart);
                            }
                        });
                    }
                    State::Failed(e) => {
                        let message = e.clone();
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if theme::secondary_button(ui, None, "Close").clicked() {
                                self.state = State::Idle;
                            }
                            ui.add(egui::Label::new(egui::RichText::new(message.as_str()).color(pal.danger)).truncate())
                                .on_hover_text(message);
                        });
                    }
                    State::Idle => {}
                });
            });
        if let Some(r) = install {
            self.state = State::Installing(r.version.clone());
            self.background(ctx, move || Done::Installed(update::install(&r).map(|()| r.version)));
        }
        action
    }
}

fn first_line(notes: &str) -> String {
    let line = notes.trim().lines().next().unwrap_or("").trim();
    if line.chars().count() > 90 {
        format!("{}…", line.chars().take(90).collect::<String>())
    } else {
        line.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_checks_show_the_result_and_background_errors_stay_quiet() {
        let mut updates = Updates::new();
        let ctx = egui::Context::default();
        for (manual, failed) in [(true, false), (true, true), (false, true)] {
            let (tx, rx) = channel();
            updates.rx = Some(rx);
            updates.state = if manual { State::Checking } else { State::Idle };
            let result = if failed { Err("offline".into()) } else { Ok(None) };
            tx.send(Done::Checked(result)).unwrap();
            updates.poll(&ctx);
            match (manual, failed) {
                (true, false) => assert!(matches!(updates.state, State::Current)),
                (true, true) => assert!(matches!(&updates.state, State::Failed(e) if e == "offline")),
                _ => assert!(matches!(updates.state, State::Idle)),
            }
        }
    }

    #[test]
    fn long_notes_are_shortened_on_the_bar() {
        assert_eq!(first_line("Faster printing\nMore"), "Faster printing");
        assert_eq!(first_line(&"a".repeat(100)).chars().count(), 91);
    }
}
