//! "Continue with Google". Shown only when the account server offers it (`google:available`):
//! LL Studio Cloud does; a self-hosted server usually does not, and then the button stays hidden.
//!
//! When the server names a desktop client (`desktopClientId`), the app signs in at Google
//! itself: the browser opens Google's page, Google sends the result back to this computer
//! (a one-time address on 127.0.0.1, with PKCE), and the server exchanges that code for the
//! session (`google:withCode`), so the client secret stays on the server. Otherwise the
//! browser signs in through the server (/google/start) and the app picks up the session with
//! a one-time poll code (`google:claim`).
use crate::app::theme;
use crate::sync::{site_url, Cloud, UreqHttp};
use base64::Engine as _;
use eframe::egui::{self, RichText};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(10 * 60);
const POLL: Duration = Duration::from_secs(2);
const GOOGLE_AUTH: &str = "https://accounts.google.com/o/oauth2/v2/auth";

type Claimed = Result<Option<(String, String)>, String>;

enum Step {
    Idle,
    /// The browser is open; the app asks the server every two seconds.
    Waiting { poll: String, since: Instant, next: Instant, rx: Option<mpsc::Receiver<Claimed>> },
    /// The browser is open at Google; Google returns to this computer and the app finishes.
    Direct { rx: mpsc::Receiver<Result<(String, String), String>>, cancel: Arc<AtomicBool> },
}

/// What the server offers: Google at all, and the desktop client for a direct sign-in.
#[derive(Clone, PartialEq)]
struct Offer {
    google: bool,
    desktop: Option<String>,
}

pub struct GoogleSignIn {
    step: Step,
    /// What the server offers, and for which server address it was asked.
    available: Option<(String, Offer)>,
    asking: Option<(String, mpsc::Receiver<Offer>)>,
}

/// What happened, for the sign-in form to show.
pub enum Outcome {
    Done(String),
    Failed(String),
}

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    getrandom::getrandom(&mut bytes).expect("random bytes");
    bytes
}

fn poll_code() -> String {
    random_bytes::<24>().iter().map(|b| format!("{b:02x}")).collect()
}

fn encode(v: &str) -> String {
    v.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn decode(v: &str) -> String {
    let bytes = v.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                match std::str::from_utf8(&bytes[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    Some(b) => out.push(b),
                    None => out.extend_from_slice(&bytes[i..i + 3]),
                }
                i += 3;
                continue;
            }
            b'+' => out.push(b' '),
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// PKCE (RFC 7636): a random verifier and its S256 challenge.
fn pkce() -> (String, String) {
    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let verifier = b64.encode(random_bytes::<32>());
    let challenge = b64.encode(Sha256::digest(verifier.as_bytes()));
    (verifier, challenge)
}

/// The value of `key` in a request target such as `/?code=…&state=…`.
fn query_value(target: &str, key: &str) -> Option<String> {
    let query = target.split_once('?')?.1;
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        (k == key).then(|| decode(v))
    })
}

fn reply(mut stream: TcpStream, title: &str, text: &str) {
    let body = format!(
        "<!doctype html><meta charset=utf-8><title>LL Studio</title><body style=\"font:16px system-ui;background:#000;color:#eee;display:grid;place-items:center;height:90vh;margin:0\"><div style=\"max-width:28rem;text-align:center\"><h1 style=\"color:#93f1f7;font-size:1.5rem\">{title}</h1><p>{text}</p></div>"
    );
    let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n{body}", body.len());
}

/// Waits for Google to send the browser back to `listener` with this sign-in's `state`;
/// returns the authorization code.
fn wait_for_code(listener: &TcpListener, state: &str, cancel: &AtomicBool) -> Result<String, String> {
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let started = Instant::now();
    while started.elapsed() < WAIT {
        if cancel.load(Ordering::Relaxed) {
            return Err(String::new());
        }
        let stream = match listener.accept() {
            Ok((s, _)) => s,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(150));
                continue;
            }
            Err(e) => return Err(e.to_string()),
        };
        stream.set_nonblocking(false).map_err(|e| e.to_string())?;
        stream.set_read_timeout(Some(Duration::from_secs(5))).map_err(|e| e.to_string())?;
        let mut line = String::new();
        if BufReader::new(&stream).read_line(&mut line).is_err() {
            continue;
        }
        // "GET /?code=…&state=… HTTP/1.1"; anything else (a favicon) is not the answer.
        let target = line.split_whitespace().nth(1).unwrap_or("");
        if query_value(target, "state").as_deref() != Some(state) {
            reply(stream, "Nothing to do here", "This page belongs to a LL Studio sign-in. You can close this tab.");
            continue;
        }
        if let Some(error) = query_value(target, "error") {
            reply(stream, "Sign-in cancelled", "Go back to LL Studio to try again. You can close this tab.");
            return Err(if error == "access_denied" { String::new() } else { format!("Google said: {error}") });
        }
        let Some(code) = query_value(target, "code") else {
            reply(stream, "Sign-in did not work", "Go back to LL Studio and try again.");
            return Err("Google sent no sign-in code".into());
        };
        reply(stream, "You're signed in", "Go back to LL Studio: it finishes signing in by itself. You can close this tab.");
        return Ok(code);
    }
    Err("Google sign-in took too long; try again".into())
}

fn spawn<T: Send + 'static>(ctx: &egui::Context, cloud: &Arc<Mutex<Cloud>>, work: impl FnOnce(&crate::sync::Public) -> T + Send + 'static) -> mpsc::Receiver<T> {
    let (tx, rx) = mpsc::channel();
    let (cloud, ctx) = (cloud.clone(), ctx.clone());
    std::thread::spawn(move || {
        // Only the address is needed: a slow server must not hold the account meanwhile.
        let service = cloud.lock().unwrap_or_else(|e| e.into_inner()).public();
        let _ = tx.send(work(&service));
        ctx.request_repaint();
    });
    rx
}

/// A session from a Cloud reply such as `{token, email}`.
fn session_of(r: &serde_json::Value) -> Result<(String, String), String> {
    let token = r["token"].as_str().filter(|t| !t.is_empty()).ok_or("The server gave no session")?;
    Ok((token.to_string(), r["email"].as_str().unwrap_or("").to_string()))
}

impl GoogleSignIn {
    pub fn new() -> Self {
        Self { step: Step::Idle, available: None, asking: None }
    }

    /// Opens Google's sign-in page for the desktop client and waits on a loopback address.
    fn start_direct(ctx: &egui::Context, cloud: &Arc<Mutex<Cloud>>, client_id: &str, device: &str) -> Result<Step, String> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| format!("Could not wait for Google: {e}"))?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let redirect = format!("http://127.0.0.1:{port}");
        let (verifier, challenge) = pkce();
        let state = poll_code();
        let url = format!(
            "{GOOGLE_AUTH}?client_id={}&redirect_uri={}&response_type=code&scope=openid%20email%20profile&code_challenge={challenge}&code_challenge_method=S256&state={state}&prompt=select_account",
            encode(client_id),
            encode(&redirect)
        );
        ctx.open_url(egui::OpenUrl::new_tab(url));
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let (cloud, ctx, stop, device) = (cloud.clone(), ctx.clone(), cancel.clone(), device.to_string());
        std::thread::spawn(move || {
            let result = wait_for_code(&listener, &state, &stop).and_then(|code| {
                let args = json!({ "code": code, "verifier": verifier, "redirectUri": redirect, "device": device });
                let service = cloud.lock().unwrap_or_else(|e| e.into_inner()).public();
                let r = service.call(&UreqHttp, "action", "google:withCode", args)?;
                session_of(&r)
            });
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        Ok(Step::Direct { rx, cancel })
    }

    fn finish(&mut self, cloud: &Arc<Mutex<Cloud>>, token: &str, email: &str) -> Outcome {
        let adopted = cloud.lock().map_err(|e| e.to_string()).and_then(|mut c| c.adopt_session(token, email));
        self.step = Step::Idle;
        match adopted {
            Ok(()) => Outcome::Done(format!("Signed in as {email}")),
            Err(e) => Outcome::Failed(e),
        }
    }

    /// Draws the button (or "finish in your browser"); returns once the sign-in ended.
    pub fn ui(&mut self, ui: &mut egui::Ui, cloud: &Arc<Mutex<Cloud>>, service: &str, device: &str) -> Option<Outcome> {
        let pal = theme::palette(ui.ctx());
        let service = service.to_string();
        match &mut self.step {
            Step::Idle => {
                self.ask_once(ui.ctx(), cloud, &service);
                let offer = match &self.available {
                    Some((asked, offer)) if *asked == service && offer.google => offer.clone(),
                    _ => return None,
                };
                ui.add_space(4.);
                let g = egui::Image::new(egui::include_image!("../../assets/brand/google-g.svg")).fit_to_exact_size(egui::vec2(16., 16.));
                let go = ui
                    .add_sized([ui.available_width(), 34.], egui::Button::image_and_text(g, RichText::new("Continue with Google").strong()))
                    .on_hover_text("Sign in, or make an account, with your Google account in the browser");
                if go.clicked() {
                    if let Some(client_id) = &offer.desktop {
                        match Self::start_direct(ui.ctx(), cloud, client_id, device) {
                            Ok(step) => self.step = step,
                            Err(e) => return Some(Outcome::Failed(e)),
                        }
                        return None;
                    }
                    let poll = poll_code();
                    let url = format!("{}/google/start?poll={}&device={}", site_url(&service), poll, encode(device));
                    ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                    let now = Instant::now();
                    self.step = Step::Waiting { poll, since: now, next: now + POLL, rx: None };
                }
                None
            }
            Step::Direct { rx, cancel } => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Finish signing in with Google in your browser…").color(pal.muted));
                });
                if ui.link("Cancel").clicked() {
                    cancel.store(true, Ordering::Relaxed);
                    self.step = Step::Idle;
                    return None;
                }
                match rx.try_recv() {
                    Ok(Ok((token, email))) => return Some(self.finish(cloud, &token, &email)),
                    // An empty message: the person cancelled at Google.
                    Ok(Err(e)) if e.is_empty() => self.step = Step::Idle,
                    Ok(Err(e)) => {
                        self.step = Step::Idle;
                        return Some(Outcome::Failed(e));
                    }
                    Err(mpsc::TryRecvError::Disconnected) => self.step = Step::Idle,
                    Err(mpsc::TryRecvError::Empty) => ui.ctx().request_repaint_after(Duration::from_millis(500)),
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
                        Ok(Some((token, email))) => return Some(self.finish(cloud, &token, &email)),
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
                        let r = c.call(&UreqHttp, "mutation", "google:claim", json!({ "poll": poll }))?;
                        Ok(r["token"].as_str().map(|t| (t.to_string(), r["email"].as_str().unwrap_or("").to_string())))
                    }));
                    *next = Instant::now() + POLL;
                }
                ui.ctx().request_repaint_after(Duration::from_millis(500));
                None
            }
        }
    }

    /// Asks the server once what it offers (again after the server changes).
    fn ask_once(&mut self, ctx: &egui::Context, cloud: &Arc<Mutex<Cloud>>, service: &str) {
        if let Some((asked, rx)) = &self.asking {
            if let Ok(offer) = rx.try_recv() {
                self.available = Some((asked.clone(), offer));
                self.asking = None;
            }
            return;
        }
        if self.available.as_ref().is_some_and(|(s, _)| s == service) {
            return;
        }
        let rx = spawn(ctx, cloud, |c| {
            c.call(&UreqHttp, "query", "google:available", json!({}))
                .map(|r| Offer {
                    google: r["google"].as_bool().unwrap_or(false),
                    desktop: r["desktopClientId"].as_str().filter(|s| !s.is_empty()).map(str::to_string),
                })
                .unwrap_or(Offer { google: false, desktop: None })
        });
        self.asking = Some((service.to_string(), rx));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_values_are_encoded() {
        assert_eq!(encode("Ravi's PC"), "Ravi%27s%20PC");
    }

    #[test]
    fn google_answers_are_read() {
        let target = "/?state=abc&code=4%2F0AVG-x_y&scope=email%20openid";
        assert_eq!(query_value(target, "code").as_deref(), Some("4/0AVG-x_y"));
        assert_eq!(query_value(target, "state").as_deref(), Some("abc"));
        assert_eq!(query_value(target, "error"), None);
        assert_eq!(query_value("/favicon.ico", "state"), None);
    }

    #[test]
    fn pkce_challenge_is_the_verifiers_hash() {
        let (verifier, challenge) = pkce();
        assert_eq!(verifier.len(), 43);
        let expected = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        assert_eq!(challenge, expected);
    }

    #[test]
    fn the_loopback_waits_for_its_own_state() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let browser = std::thread::spawn(move || {
            for target in ["/favicon.ico", "/?state=other&code=x", "/?state=mine&code=good"] {
                let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
                write!(s, "GET {target} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
                let mut answer = String::new();
                let _ = std::io::Read::read_to_string(&mut s, &mut answer);
            }
        });
        assert_eq!(wait_for_code(&listener, "mine", &AtomicBool::new(false)), Ok("good".to_string()));
        browser.join().unwrap();
    }
}
