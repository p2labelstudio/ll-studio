//! "Continue with Google": the browser signs in at Google through LL Studio Cloud, and the app
//! picks up the session with a one-time poll code (the server's /google/start and sso:claim).
//! Shown only when the account server offers it (`sso:googleAvailable`): LL Studio Cloud does;
//! a self-hosted server usually does not, and then the button stays hidden.
use crate::app::theme;
use crate::sync::{site_url, Cloud, UreqHttp};
use eframe::egui::{self, RichText};
use serde_json::json;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(10 * 60);
const POLL: Duration = Duration::from_secs(2);

type Claimed = Result<Option<(String, String)>, String>;

enum Step {
    Idle,
    /// The browser is open; the app asks the server every two seconds.
    Waiting { poll: String, since: Instant, next: Instant, rx: Option<mpsc::Receiver<Claimed>> },
}

pub struct GoogleSignIn {
    step: Step,
    /// Whether the server offers Google sign-in, and for which server address it was asked.
    available: Option<(String, bool)>,
    asking: Option<(String, mpsc::Receiver<bool>)>,
}

/// What happened, for the sign-in form to show.
pub enum Outcome {
    Done(String),
    Failed(String),
}

fn poll_code() -> String {
    let mut bytes = [0u8; 24];
    getrandom::getrandom(&mut bytes).expect("random bytes");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn encode(v: &str) -> String {
    v.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn spawn<T: Send + 'static>(ctx: &egui::Context, cloud: &Arc<Mutex<Cloud>>, work: impl FnOnce(&mut Cloud) -> T + Send + 'static) -> mpsc::Receiver<T> {
    let (tx, rx) = mpsc::channel();
    let (cloud, ctx) = (cloud.clone(), ctx.clone());
    std::thread::spawn(move || {
        let _ = tx.send(work(&mut cloud.lock().unwrap_or_else(|e| e.into_inner())));
        ctx.request_repaint();
    });
    rx
}

impl GoogleSignIn {
    pub fn new() -> Self {
        Self { step: Step::Idle, available: None, asking: None }
    }

    /// Draws the button (or "finish in your browser"); returns once the sign-in ended.
    pub fn ui(&mut self, ui: &mut egui::Ui, cloud: &Arc<Mutex<Cloud>>, device: &str) -> Option<Outcome> {
        let pal = theme::palette(ui.ctx());
        let service = cloud.lock().map(|c| c.service().to_string()).unwrap_or_default();
        match &mut self.step {
            Step::Idle => {
                self.ask_once(ui.ctx(), cloud, &service);
                if self.available.as_ref() != Some(&(service.clone(), true)) {
                    return None;
                }
                ui.add_space(4.);
                let go = ui
                    .add_sized([ui.available_width(), 34.], egui::Button::new(RichText::new("Continue with Google").strong()))
                    .on_hover_text("Sign in, or make an account, with your Google account in the browser");
                ui.label(RichText::new("Works with LL Studio Cloud accounts (p2label.com).").small().color(pal.muted));
                if go.clicked() {
                    let poll = poll_code();
                    let url = format!("{}/google/start?poll={}&device={}", site_url(&service), poll, encode(device));
                    ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                    let now = Instant::now();
                    self.step = Step::Waiting { poll, since: now, next: now + POLL, rx: None };
                }
                None
            }
            Step::Waiting { poll, since, next, rx } => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Finish signing in with Google in your browser…").color(pal.muted));
                });
                let cancel = ui.link("Cancel").clicked();
                if let Some(r) = rx.as_ref().and_then(|r| r.try_recv().ok()) {
                    *rx = None;
                    match r {
                        Ok(Some((token, email))) => {
                            let adopted = cloud.lock().map_err(|e| e.to_string()).and_then(|mut c| c.adopt_session(&token, &email));
                            self.step = Step::Idle;
                            return Some(match adopted {
                                Ok(()) => Outcome::Done(format!("Signed in as {email}")),
                                Err(e) => Outcome::Failed(e),
                            });
                        }
                        Ok(None) => {}
                        Err(e) => {
                            self.step = Step::Idle;
                            return Some(Outcome::Failed(e));
                        }
                    }
                }
                if cancel || since.elapsed() > WAIT {
                    self.step = Step::Idle;
                    return None;
                }
                if rx.is_none() && Instant::now() >= *next {
                    let poll = poll.clone();
                    *rx = Some(spawn(ui.ctx(), cloud, move |c| {
                        let r = c.call_public(&UreqHttp, "mutation", "sso:claim", json!({ "poll": poll }))?;
                        Ok(r["token"].as_str().map(|t| (t.to_string(), r["email"].as_str().unwrap_or("").to_string())))
                    }));
                    *next = Instant::now() + POLL;
                }
                ui.ctx().request_repaint_after(Duration::from_millis(500));
                None
            }
        }
    }

    /// Asks the server once whether it offers Google sign-in (again after the server changes).
    fn ask_once(&mut self, ctx: &egui::Context, cloud: &Arc<Mutex<Cloud>>, service: &str) {
        if let Some((asked, rx)) = &self.asking {
            if let Ok(yes) = rx.try_recv() {
                self.available = Some((asked.clone(), yes));
                self.asking = None;
            }
            return;
        }
        if self.available.as_ref().is_some_and(|(s, _)| s == service) {
            return;
        }
        let rx = spawn(ctx, cloud, |c| {
            c.call_public(&UreqHttp, "query", "sso:googleAvailable", json!({}))
                .map(|r| r["google"].as_bool().unwrap_or(false))
                .unwrap_or(false)
        });
        self.asking = Some((service.to_string(), rx));
    }
}

#[cfg(test)]
mod tests {
    use super::encode;

    #[test]
    fn query_values_are_encoded() {
        assert_eq!(encode("Ravi's PC"), "Ravi%27s%20PC");
    }
}
