//! Account and sync on the desktop: sign in, keep chosen templates, printers and print
//! history the same as on the phone app. Network calls run on a worker thread; the
//! template library is only touched on the UI thread (see `crate::sync`).
use super::theme;
use crate::fonts::LabelFont;
use eframe::egui::{self, RichText};
use crate::{
    library::Library,
    print::direct,
    sync::{
        account::Plan, uint, Cloud, Exchange, Report, UreqHttp, DATA, HISTORY, PRINTER, SETTINGS,
    },
};
use serde_json::{json, Value};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

/// Where suggestions and problem reports go.
const SUPPORT_EMAIL: &str = "support@p2label.com";
const TERMS_URL: &str = "https://p2label.com/terms";
const PRIVACY_URL: &str = "https://p2label.com/privacy";
/// Where people who like LL Studio can review it.
const REVIEW_URL: &str = "https://www.g2.com/products/ll-studio/take_survey";

enum Done {
    Account(Result<String, String>),
    Exchanged(Result<Exchange, String>),
    Saved(Result<Exchange, String>),
    Received(Result<Option<Exchange>, String>),
    Summary(Option<Value>),
    Plan(Result<Plan, String>),
}

/// How often the plan is checked while the app runs.
const PLAN_EVERY: Duration = Duration::from_secs(3 * 3600);

pub struct CloudPanel {
    cloud: Arc<Mutex<Cloud>>,
    email: String,
    password: String,
    /// Sign-up only: the person's name and (optional) company.
    name: String,
    company: String,
    creating: bool,
    /// "Continue with Google" (LL Studio Cloud accounts).
    google: super::google::GoogleSignIn,
    /// A message from the sign-in form for the status line (Google sign-in finished or failed).
    note: Option<(String, bool)>,
    /// Anonymous usage data and the feedback card (usage.rs).
    pub usage: super::usage::Usage,
    working: Option<mpsc::Receiver<Done>>,
    /// What the worker is doing, shown beside the spinner.
    stage: &'static str,
    manual_sync: bool,
    summary: Option<Value>,
    /// Whether this PC's printers are offered to the account's other devices.
    pub share: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    last_attempt: Instant,
    next_receive: Instant,
    sync_paused: bool,
    receive_backoff: u64,
    saved: std::collections::VecDeque<String>,
    pub updated_labels: Vec<String>,
    confirm_delete: bool,
    /// Account state as last read. The worker holds the cloud while it is on the
    /// network, so the screen draws from this copy and never waits for it.
    signed_in: bool,
    account: String,
    last_sync: u64,
    history: Vec<Value>,
    data_files: Vec<(String, serde_json::Value)>,
    /// A theme chosen on another device, not yet applied here.
    theme: Option<bool>,
    /// Print jobs noted while a sync was running.
    waiting: Vec<(String, Value)>,
    /// Set when something worth syncing changed (a save, a print, a cloud toggle).
    pub dirty: bool,
    /// The plan as last known (cached on disk; Free when unknown or too old).
    plan: Plan,
    /// The plan as the service sent it (usage lists), for the plan window.
    plan_details: Option<Value>,
    plan_checked: Option<Instant>,
    /// New labels go to the team from the start (set by the last sync).
    share_new: bool,
    /// Asked to share every label kept only here; done where the library can be changed.
    share_all: bool,
    /// The server field on the sign-in page, and whether "Your own server" is chosen.
    server_input: String,
    /// The server in use, kept here so drawing never waits for a request that holds the account.
    service: String,
    own_server: bool,
    /// Drawn as the first screen (the sign-in gate): only the form, no settings around it.
    pub in_gate: bool,
    /// Forgotten password: None, or whether the code was sent.
    reset: Option<bool>,
    reset_code: String,
    /// Changing the password while signed in.
    change_open: bool,
    current_password: String,
    new_password: String,
}

fn log_plan_problem(e: &str) {
    eprintln!("plan check: {e}");
}

fn folder() -> std::path::PathBuf {
    crate::sync::desktop_folder()
}

fn ago(ms: u64) -> String {
    if ms == 0 {
        return "never".into();
    }
    chrono::DateTime::from_timestamp_millis(ms as i64)
        .map(|t| {
            t.with_timezone(&chrono::Local)
                .format("%d %b %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

/// A direct printer in the form the phone app keeps printers, when the phone can reach
/// the same printer (network, Bluetooth LE, AirPrint).
fn shared_printer(p: &direct::DirectPrinter) -> Option<(String, Value)> {
    let (scheme, rest) = p.address.split_once("://")?;
    let (link, address) = match scheme {
        "tcp" => ("Tcp", rest.trim_end_matches(":9100").to_string()),
        "ble" => ("Ble", rest.to_string()),
        "ipp" => ("Ipp", p.address.clone()),
        _ => return None,
    };
    let id: String = format!("pc-{link}-{address}")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    Some((
        id.clone(),
        json!({ "id": id, "name": p.name, "link": link, "address": address, "dpi": 203, "v2": true }),
    ))
}

/// The desktop address of a printer the phone added, if the PC can reach it.
fn local_address(body: &Value) -> Option<String> {
    let address = body["address"].as_str().filter(|a| !a.is_empty())?;
    match body["link"].as_str()? {
        "Tcp" => Some(format!(
            "tcp://{address}{}",
            if address.contains(':') { "" } else { ":9100" }
        )),
        "Ble" => Some(format!("ble://{address}")),
        "Ipp" => Some(if address.contains("://") {
            address.to_string()
        } else {
            format!("ipp://{address}")
        }),
        _ => None,
    }
}

/// One field of the sign-in form under its name.
fn field(ui: &mut egui::Ui, name: &str, value: &mut String, example: &str, secret: bool) -> egui::Response {
    let label = ui.label(RichText::new(name).color(theme::palette(ui.ctx()).muted));
    ui.add(
        egui::TextEdit::singleline(value)
            .password(secret)
            .hint_text(theme::hint(ui, example))
            .margin(egui::Margin::symmetric(8, 6))
            .desired_width(f32::INFINITY),
    )
    .labelled_by(label.id)
}

impl CloudPanel {
    pub fn new() -> Self {
        let mut panel = Self {
            cloud: Arc::new(Mutex::new(Cloud::open(folder()))),
            email: String::new(),
            password: String::new(),
            name: String::new(),
            company: String::new(),
            google: super::google::GoogleSignIn::new(),
            note: None,
            usage: super::usage::Usage::new(false, "Community"),
            creating: false,
            working: None,
            stage: "",
            manual_sync: false,
            summary: None,
            share: None,
            last_attempt: Instant::now() - Duration::from_secs(3600),
            sync_paused: false,
            next_receive: Instant::now() + Duration::from_secs(8),
            receive_backoff: 0,
            saved: Default::default(),
            updated_labels: Vec::new(),
            confirm_delete: false,
            signed_in: false,
            account: String::new(),
            last_sync: 0,
            history: Vec::new(),
            data_files: Vec::new(),
            theme: None,
            waiting: Vec::new(),
            dirty: true,
            plan: Plan::device(),
            plan_details: None,
            plan_checked: None,
            share_new: false,
            share_all: false,
            server_input: String::new(),
            service: String::new(),
            own_server: false,
            in_gate: false,
            reset: None,
            reset_code: String::new(),
            change_open: false,
            current_password: String::new(),
            new_password: String::new(),
        };
        {
            let (custom, service) = {
                let c = panel.cloud();
                (c.custom_server(), c.service().to_string())
            };
            // LL Studio Cloud, unless a server of your own is set (the community edition
            // starts with your own server; LL Studio Cloud is one choice away).
            let on_cloud = service.trim_end_matches('/') == crate::sync::CLOUD_SERVICE;
            panel.own_server = !on_cloud && (custom || crate::sync::default_service().is_empty());
            panel.server_input = if custom && !on_cloud { service.clone() } else { String::new() };
            panel.service = service;
        }
        panel.refresh();
        panel
    }

    /// Only while no worker is running (it holds the lock for its whole job).
    /// The server in use, "" when none is chosen.
    pub fn server(&self) -> String {
        self.cloud().service().to_string()
    }

    fn cloud(&self) -> std::sync::MutexGuard<'_, Cloud> {
        self.cloud.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Re-reads the account state after work finished.
    fn refresh(&mut self) {
        for (id, body) in std::mem::take(&mut self.waiting) {
            let _ = self.cloud().put(HISTORY, &id, &body);
        }
        let (signed_in, account, last_sync, mut history, data_files) = {
            let c = self.cloud();
            (
                c.signed_in(),
                c.email().unwrap_or("").to_string(),
                c.last_sync(),
                c.list(HISTORY)
                    .into_iter()
                    .map(|(_, b)| b)
                    .collect::<Vec<_>>(),
                c.list(DATA),
            )
        };
        self.data_files = data_files;
        let (plan, details, share_new) = {
            let c = self.cloud();
            (c.plan(), c.plan_details(), c.shares_new())
        };
        (self.plan, self.plan_details, self.share_new) = (plan, details, share_new);
        history.sort_by_key(|b| std::cmp::Reverse(uint(&b["time"]).unwrap_or(0)));
        (self.signed_in, self.account, self.last_sync, self.history) =
            (signed_in, account, last_sync, history);
    }

    pub fn start_usage(&mut self, edition: &'static str) {
        self.usage = super::usage::Usage::new(edition != "Community", edition);
        self.usage.start(&self.account);
    }

    pub fn signed_in(&self) -> bool {
        self.signed_in
    }

    /// Re-reads the account after an edition signed it in another way (single sign-on).
    pub fn signed_in_elsewhere(&mut self, ctx: &egui::Context, library: &Library) {
        self.refresh();
        self.usage.account(&self.account);
        self.plan_checked = None;
        self.dirty = true;
        self.sync(ctx, library);
    }

    /// The server chosen on the sign-in page: shows the field, applies a change.
    fn server_choice(&mut self, ui: &mut egui::Ui) {
        let pal = theme::palette(ui.ctx());
        let community = crate::sync::default_service().is_empty();
        if !self.own_server {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Your account is on LL Studio Cloud.").color(pal.muted).small());
                if ui.link(RichText::new("Use your own server").small()).clicked() {
                    self.own_server = true;
                }
            });
            return;
        }
        let mut problem = None;
        ui.horizontal(|ui| {
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.server_input)
                    .hint_text(theme::hint(ui, "Server address, e.g. 192.168.1.20:3210"))
                    .desired_width(ui.available_width() - 70.),
            );
            let changed = crate::sync::normalize_server(&self.server_input).is_ok_and(|s| s != self.service);
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.add_enabled(changed, egui::Button::new("Use")).clicked() || (changed && enter)) && !self.busy() {
                let input = self.server_input.clone();
                let result = self.cloud().set_server(&input);
                match result {
                    Ok(()) => {
                        let now = self.cloud().service().to_string();
                        self.service = now;
                        self.server_input = self.service.clone();
                    }
                    Err(e) => problem = Some(e),
                }
            }
        });
        if let Some(e) = problem {
            ui.colored_label(pal.danger, e);
        }
        let current = &self.service;
        let note = if current.is_empty() || current.trim_end_matches('/') == crate::sync::CLOUD_SERVICE {
            "The address of the LL Studio server your company runs. Type it, then press Use.".to_string()
        } else {
            format!("Signing in to {current}")
        };
        ui.label(RichText::new(note).color(pal.muted).small());
        ui.add_space(4.);
        // LL Studio Cloud: the build's own default when that is it, else its address.
        if ui.link("No server? Use LL Studio Cloud").clicked() && !self.busy() {
            self.own_server = false;
            let mut cloud = self.cloud();
            let _ = cloud.set_server(if community { crate::sync::CLOUD_SERVICE } else { "" });
            let service = cloud.service().to_string();
            drop(cloud);
            self.service = service;
        }
        if community {
            ui.label(RichText::new("A 14-day trial of every feature, then the free plan.").color(pal.muted).small());
        }
    }

    /// "Forgot your password?": an emailed code, then a new password.
    fn reset_form(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let code_sent = self.reset.unwrap_or(false);
        ui.label(RichText::new("Reset your password").strong());
        ui.add(egui::TextEdit::singleline(&mut self.email).hint_text(theme::hint(ui, "Email")).desired_width(f32::INFINITY));
        if !code_sent {
            let can = self.email.contains('@') && !self.busy();
            if ui.add_enabled(can, egui::Button::new("Email me a code")).clicked() {
                let email = self.email.trim().to_string();
                self.reset = Some(true);
                self.spawn("Sending…", ctx, move |cloud| {
                    let sent = cloud.request_reset(&UreqHttp, &email);
                    Done::Account(sent.map(|_| "If the address has an account, a code is on its way. It works for 30 minutes.".to_string()))
                });
            }
        } else {
            ui.add(egui::TextEdit::singleline(&mut self.reset_code).hint_text(theme::hint(ui, "Code from the email")).desired_width(f32::INFINITY));
            ui.add(
                egui::TextEdit::singleline(&mut self.password)
                    .password(true)
                    .hint_text(theme::hint(ui, "New password (at least 8 characters)"))
                    .desired_width(f32::INFINITY),
            );
            let ready = self.reset_code.trim().len() >= 6 && self.password.len() >= 8 && !self.busy();
            if ui.add_enabled(ready, egui::Button::new("Set password and sign in")).clicked() {
                let (email, code, password) = (self.email.trim().to_string(), self.reset_code.trim().to_string(), self.password.clone());
                self.spawn("Signing in…", ctx, move |cloud| {
                    let done = cloud.reset_password(&UreqHttp, &email, &code, &password, &crate::sync::device_name());
                    Done::Account(done.map(|_| "Password changed. Signed in.".to_string()))
                });
            }
        }
        if ui.link("Back to sign in").clicked() {
            self.reset = None;
        }
    }

    /// Signed in: change the password (other devices are signed out).
    fn change_password_form(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if !self.change_open {
            if ui.link("Change password").clicked() {
                self.change_open = true;
            }
            return;
        }
        theme::section(ui, "Change password");
        ui.add(egui::TextEdit::singleline(&mut self.current_password).password(true).hint_text(theme::hint(ui, "Current password")).desired_width(f32::INFINITY));
        ui.add(
            egui::TextEdit::singleline(&mut self.new_password)
                .password(true)
                .hint_text(theme::hint(ui, "New password (at least 8 characters)"))
                .desired_width(f32::INFINITY),
        );
        ui.horizontal(|ui| {
            let ready = !self.current_password.is_empty() && self.new_password.len() >= 8 && !self.busy();
            if ui.add_enabled(ready, egui::Button::new("Change")).clicked() {
                let (current, new) = (std::mem::take(&mut self.current_password), std::mem::take(&mut self.new_password));
                self.change_open = false;
                self.spawn("Saving…", ctx, move |cloud| {
                    let done = cloud.change_password(&UreqHttp, &current, &new);
                    Done::Account(done.map(|_| "Password changed. Your other devices sign in again.".to_string()))
                });
            }
            if ui.button("Cancel").clicked() {
                self.change_open = false;
                self.current_password.clear();
                self.new_password.clear();
            }
        });
    }

    /// The plan to work with now.
    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    /// The account, for screens that run their own network calls on a worker thread.
    pub fn handle(&self) -> Arc<Mutex<Cloud>> {
        self.cloud.clone()
    }

    /// Asks for the plan again soon (after a purchase, a team change).
    pub fn recheck_plan(&mut self) {
        self.plan_checked = None;
    }

    /// Re-reads the cached plan after another screen changed it.
    pub fn reload_plan(&mut self) {
        if !self.busy() {
            let (plan, details) = {
                let c = self.cloud();
                (c.plan(), c.plan_details())
            };
            (self.plan, self.plan_details) = (plan, details);
        } else {
            self.plan_checked = None;
        }
    }

    pub fn plan_details(&self) -> Option<&Value> {
        self.plan_details.as_ref()
    }

    /// Whether background work holds the account. Other windows (plan, team, Google) run
    /// their own requests on it, and waiting for one here would freeze the app.
    pub fn busy(&self) -> bool {
        self.working.is_some() || matches!(self.cloud.try_lock(), Err(std::sync::TryLockError::WouldBlock))
    }

    pub fn syncing(&self) -> bool {
        self.working.is_some() && self.stage == "Syncing…"
    }

    pub fn sync_now(&mut self, ctx: &egui::Context, library: &Library) {
        if self.signed_in() && !self.busy() {
            self.manual_sync = true;
            self.sync(ctx, library);
        }
    }

    fn spawn(
        &mut self,
        stage: &'static str,
        ctx: &egui::Context,
        work: impl FnOnce(&mut Cloud) -> Done + Send + 'static,
    ) {
        let (tx, rx) = mpsc::channel();
        let cloud = self.cloud.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let done = work(&mut cloud.lock().unwrap_or_else(|e| e.into_inner()));
            let _ = tx.send(done);
            ctx.request_repaint();
        });
        self.working = Some(rx);
        self.stage = stage;
    }

    /// Coalesce repeated saves, including those made while a worker is busy.
    pub fn has_pending_saves(&self) -> bool {
        !self.busy() && !self.saved.is_empty()
    }

    pub fn saved_label(&mut self, id: &str) {
        if self.signed_in && !self.saved.iter().any(|item| item == id) {
            self.saved.push_back(id.to_owned());
        }
    }

    /// Starts a sync: what changed here is collected now, the network part runs aside.
    pub fn sync(&mut self, ctx: &egui::Context, library: &Library) {
        if self.busy() || !self.signed_in() {
            return;
        }
        if let Err(error) = library.check_current() {
            self.sync_paused = true;
            self.manual_sync = false;
            self.note = Some((error, true));
            self.saved.clear();
            return;
        }
        self.sync_paused = false;
        // Printers the phone can also use travel with the account.
        // One someone saved already, here or on another device, stays as it is.
        let known: Vec<String> = self.cloud().list(PRINTER).iter().filter_map(|(_, b)| local_address(b)).collect();
        for p in direct::saved().iter().filter(|p| !known.contains(&p.address)) {
            if let Some((id, body)) = shared_printer(p) {
                let _ = self.cloud().put(PRINTER, &id, &body);
            }
        }
        let outgoing = self.cloud().outgoing(library);
        self.dirty = false;
        self.saved.clear();
        self.last_attempt = Instant::now();
        self.spawn("Syncing…", ctx, move |cloud| {
            Done::Exchanged(cloud.exchange(&UreqHttp, outgoing))
        });
    }

    /// Keeps a spreadsheet that labels were printed from, so the phone can use it too.
    pub fn keep_data(&mut self, table: &crate::data::DataSource) {
        if self.busy() || !self.signed_in() || table.rows.is_empty() {
            return;
        }
        let id: String = table
            .name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || ".-_".contains(c) {
                    c
                } else {
                    '_'
                }
            })
            .take(80)
            .collect();
        let id = if id.is_empty() {
            "data".to_string()
        } else {
            id
        };
        let body = json!({ "name": table.name, "sheet": table.sheet, "headers": table.headers, "rows": table.rows, "exact": table.exact });
        if self.cloud().put(DATA, &id, &body).unwrap_or(false) {
            self.dirty = true;
            self.refresh();
        }
    }

    /// Data files kept in the account (from this PC or the phone): (id, document).
    pub fn data_files(&self) -> &[(String, serde_json::Value)] {
        &self.data_files
    }

    pub fn forget_data(&mut self, id: &str) {
        if self.busy() {
            return;
        }
        let _ = self.cloud().remove(DATA, id);
        self.dirty = true;
        self.refresh();
    }

    /// Light or dark, shared with the phone. Keeps the phone's language setting.
    pub fn set_theme(&mut self, dark: bool) {
        if self.busy() || !self.signed_in() {
            return;
        }
        let mut body = self
            .cloud()
            .get(SETTINGS, "app")
            .unwrap_or_else(|| json!({}));
        body["theme"] = json!(if dark { "dark" } else { "light" });
        if self.cloud().put(SETTINGS, "app", &body).unwrap_or(false) {
            self.dirty = true;
        }
    }

    /// A theme chosen on another device since the last call: Some(dark).
    pub fn take_theme(&mut self) -> Option<bool> {
        self.theme.take()
    }

    /// Notes a finished print job in the shared history.
    pub fn record_print(&mut self, label: &str, printer: &str, template: Option<&str>, labels: usize) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        let body = json!({ "name": label, "printer": printer, "labels": labels.max(1), "copies": 1, "time": now, "device": crate::sync::device_name(), "template": template.unwrap_or("") });
        self.waiting.push((format!("h{now}"), body));
        if !self.busy() {
            self.refresh();
        }
        self.dirty = true;
    }

    /// Finishes background work; returns a message to show (text, is an error). Call
    /// every frame.
    pub fn poll(
        &mut self,
        ctx: &egui::Context,
        library: &mut Library,
        font: &LabelFont,
        hidden: bool,
    ) -> Option<(String, bool)> {
        library.share_new = self.share_new;
        if std::mem::take(&mut self.share_all) {
            let alone: Vec<String> = library.entries().iter().filter(|m| !m.deleted && !m.cloud).map(|m| m.id.clone()).collect();
            for id in alone {
                if let Err(e) = library.set_cloud(&id, true) {
                    return Some((e, true));
                }
            }
            self.sync(ctx, library);
        }
        // Drain saves ahead of routine work. A receive check must never move
        // the periodic full-sync deadline or trigger another summary request.
        let wait = Duration::from_secs(if self.dirty { 5 } else { 300 });
        if !self.signed_in {
            self.saved.clear();
        } else if !self.busy() {
            // Never read the index on every repaint. Check only when a saved
            // label or a receive request would otherwise leave the device.
            if !self.sync_paused && (!self.saved.is_empty() || Instant::now() >= self.next_receive) {
                if let Err(error) = library.check_current() {
                    self.sync_paused = true;
                    self.note = Some((error, true));
                }
            }
            if self.sync_paused {
                self.saved.clear();
            }
            while let Some(id) = self.saved.pop_front() {
                let outgoing = self.cloud().saved_label(library, &id);
                if !outgoing.is_empty() {
                    self.spawn("Syncing…", ctx, move |cloud| Done::Saved(cloud.exchange(&UreqHttp, outgoing)));
                    break;
                }
            }
            if !self.busy() {
                if self.plan_checked.is_none_or(|t| t.elapsed() > PLAN_EVERY) {
                    self.plan_checked = Some(Instant::now());
                    self.spawn("", ctx, |cloud| Done::Plan(cloud.refresh_plan(&UreqHttp)));
                } else if self.sync_paused {
                    // Manual Sync rechecks the snapshot. Account operations still run.
                } else if self.last_attempt.elapsed() >= wait {
                    self.sync(ctx, library);
                } else if Instant::now() >= self.next_receive {
                    self.spawn("", ctx, |cloud| Done::Received(cloud.receive_changes(&UreqHttp)));
                } else {
                    let remaining = wait.saturating_sub(self.last_attempt.elapsed());
                    ctx.request_repaint_after(remaining.min(self.next_receive.saturating_duration_since(Instant::now())));
                }
            }
        }

        if let Some(note) = self.note.take() {
            return Some(note);
        }
        let done = self.working.as_ref()?.try_recv().ok()?;
        self.working = None;
        ctx.request_repaint();
        let full = matches!(done, Done::Exchanged(_));
        if full || matches!(done, Done::Saved(_) | Done::Received(_)) {
            let failed = matches!(done, Done::Received(Err(_)) | Done::Saved(Err(_)) | Done::Exchanged(Err(_)));
            if failed && self.receive_backoff == 0 { self.usage.event("sync_failed", "", 0); }
            self.receive_backoff = if failed { (self.receive_backoff * 2).clamp(16, 120) } else { 0 };
            let interval = if hidden || ctx.input(|i| i.viewport().minimized == Some(true)) { 30 } else { 8 };
            self.next_receive = Instant::now() + Duration::from_secs(interval.max(self.receive_backoff));
        }
        let done = match done {
            Done::Received(Ok(None) | Err(_)) if self.waiting.is_empty() => return None,
            Done::Received(Ok(None) | Err(_)) => { self.refresh(); return None; }
            Done::Received(Ok(Some(exchange))) => Done::Exchanged(Ok(exchange)),
            Done::Saved(result) => {
                if result.is_err() {
                    self.dirty = true;
                    self.last_attempt = Instant::now();
                }
                Done::Exchanged(result)
            }
            other => other,
        };
        let account_change = matches!(done, Done::Account(_));
        let created = self.creating && self.stage == "Signing in…" && matches!(done, Done::Account(Ok(_)));
        let message = self.finish(ctx, library, font, done, full);
        if !self.busy() {
            self.refresh();
            if account_change { self.usage.account(&self.account); }
            if created { self.usage.event("signed_up", "", 0); }
        }
        message
    }

    fn finish(
        &mut self,
        ctx: &egui::Context,
        library: &mut Library,
        font: &LabelFont,
        done: Done,
        full: bool,
    ) -> Option<(String, bool)> {
        match done {
            Done::Received(_) | Done::Saved(_) => unreachable!("handled in poll"),
            Done::Plan(result) => {
                if let Err(e) = result {
                    // Offline: the cached plan carries on; try again in a while.
                    log_plan_problem(&e);
                    self.plan_checked =
                        Some(Instant::now() - PLAN_EVERY + Duration::from_secs(600));
                }
                None
            }
            Done::Account(Ok(text)) => {
                if self.signed_in || self.cloud().signed_in() {
                    self.reset = None;
                    self.reset_code.clear();
                }
                self.password.clear();
                self.plan_checked = None;
                self.dirty = true;
                self.last_attempt = Instant::now() - Duration::from_secs(3600);
                Some((text, false))
            }
            // A new account waits for its emailed link: the form turns to "Sign in" for after.
            Done::Account(Err(e)) if e == crate::sync::VERIFY_EMAIL => {
                self.usage.event("signed_up", "", 0);
                self.creating = false;
                self.password.clear();
                Some((e, false))
            }
            Done::Account(Err(e)) | Done::Exchanged(Err(e)) => {
                self.manual_sync = false;
                Some((e, true))
            }
            Done::Summary(v) => {
                self.summary = v;
                None
            }
            Done::Exchanged(Ok(exchange)) => {
                let manual = std::mem::take(&mut self.manual_sync);
                let report: Report = self.cloud().apply(library, font, exchange);
                if !report.problems.is_empty() { self.usage.event("sync_failed", "", 0); }
                self.updated_labels = report.updated_labels;
                if report.changed.iter().any(|k| k == SETTINGS) {
                    let theme = self
                        .cloud()
                        .get(SETTINGS, "app")
                        .and_then(|b| b["theme"].as_str().map(str::to_string));
                    self.theme = match theme.as_deref() {
                        Some("dark") => Some(true),
                        Some("light") => Some(false),
                        _ => None,
                    };
                }
                if report.team_changed {
                    self.plan_checked = None;
                }
                let kept: Vec<String> = self.cloud().list(PRINTER).iter().filter_map(|(_, b)| local_address(b)).collect();
                for address in report.removed_printers.iter().filter_map(local_address).filter(|a| !kept.contains(a)) {
                    // Deleted on another device, or no longer for this person.
                    let _ = direct::remove(&address);
                }
                if report.changed.iter().any(|k| k == PRINTER) {
                    // Printers added on the phone that this PC can reach.
                    let have = direct::saved();
                    for (_, body) in self.cloud().list(PRINTER) {
                        if let Some(address) =
                            local_address(&body).filter(|a| !have.iter().any(|p| p.address == *a))
                        {
                            let _ =
                                direct::add(body["name"].as_str().unwrap_or("Printer"), &address);
                        }
                    }
                }
                if full && self.saved.is_empty() {
                    self.refresh();
                    self.spawn("", ctx, |cloud| {
                        Done::Summary(cloud.summary(&UreqHttp).ok())
                    });
                }
                match (report.problems.first(), report.sent + report.received) {
                    (Some(problem), _) => Some((problem.clone(), true)),
                    (None, 0) if manual => {
                        // "Up to date" would hide that some labels are on no other device.
                        let here = library.entries().iter().filter(|m| !m.deleted && !m.cloud).count();
                        Some((match here {
                            0 => "Everything is up to date".into(),
                            1 => "Up to date. 1 label is only on this PC".to_string(),
                            n => format!("Up to date. {n} labels are only on this PC"),
                        }, false))
                    }
                    (None, 0) => None,
                    (None, _) => Some((
                        format!("Synced: {} sent, {} received", report.sent, report.received),
                        false,
                    )),
                }
            }
        }
    }

    /// The profile window provides the scroll area for each tab.
    pub fn ui(&mut self, ui: &mut egui::Ui, library: &Library) {
        self.page(ui, library, &mut |_, _| {});
    }

    /// The same, with an edition's other sign-in methods drawn under the password form
    /// (`more` gets the address typed so far).
    pub fn ui_with(&mut self, ui: &mut egui::Ui, library: &Library, more: &mut dyn FnMut(&mut egui::Ui, &str)) {
        // On the first screen the card is as tall as the form, not as the window.
        let shrink = self.in_gate;
        egui::ScrollArea::vertical()
            .id_salt("account")
            .auto_shrink([false, shrink])
            .show(ui, |ui| self.page(ui, library, more));
    }

    /// Signing in or making an account: Google (LL Studio Cloud only), email and password,
    /// an edition's other methods (`more`), and at the foot which server this is.
    /// Title and line of the first screen, for what its form does now.
    pub fn gate_words(&self) -> (&'static str, &'static str) {
        if self.reset.is_some() {
            ("Reset your password", "We email you a code to set a new one.")
        } else if self.creating && !self.own_server {
            ("Create your account", "Free to start, with a 14-day trial of every feature.")
        } else if self.creating {
            ("Create your account", "Your labels, printers and data stay on your own server.")
        } else {
            ("Sign in to LL Studio", "Sign in to start designing and printing labels.")
        }
    }

    /// Why the button of the form is not ready, once something was typed.
    fn form_needs(&self) -> Option<&'static str> {
        let typed = !self.email.trim().is_empty() || !self.password.is_empty() || !self.name.trim().is_empty();
        let address = self.email.trim().split_once('@').is_some_and(|(who, host)| !who.is_empty() && host.contains('.') && !host.ends_with('.'));
        if !typed {
            None
        } else if self.creating && self.name.trim().is_empty() {
            Some("Type your name")
        } else if self.email.trim().is_empty() {
            Some("Type your email address")
        } else if !address {
            Some("That is not a full email address yet")
        } else if self.creating && self.password.len() < 8 {
            Some("The password needs at least 8 characters")
        } else if self.password.is_empty() {
            Some("Type your password")
        } else {
            None
        }
    }

    fn sign_in_form(&mut self, ui: &mut egui::Ui, library: &Library, more: &mut dyn FnMut(&mut egui::Ui, &str)) {
        let ctx = ui.ctx().clone();
        // Google signs in to LL Studio Cloud accounts only.
        if self.reset.is_none() && !self.own_server {
            match self.google.ui(ui, &self.cloud, &self.service, &crate::sync::device_name()) {
                Some(super::google::Outcome::Done(text)) => {
                    self.signed_in_elsewhere(&ctx, library);
                    self.note = Some((text, false));
                }
                Some(super::google::Outcome::Failed(text)) => self.note = Some((text, true)),
                None => {}
            }
        }
        if self.reset.is_some() {
            self.reset_form(ui, &ctx);
            if self.busy() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(self.stage);
                });
            }
            return;
        }
        if self.creating {
            field(ui, "Your name", &mut self.name, "", false);
        }
        field(ui, "Email", &mut self.email, "name@company.com", false);
        let entered = field(ui, "Password", &mut self.password, if self.creating { "At least 8 characters" } else { "" }, true);
        if self.creating {
            field(ui, "Company (optional)", &mut self.company, "", false);
        }
        ui.add_space(4.);
        let ready = self.email.contains('@')
            && self.password.len() >= if self.creating { 8 } else { 1 }
            && (!self.creating || !self.name.trim().is_empty())
            && !self.busy();
        let go = ui
            .add_enabled_ui(ready, |ui| {
                theme::wide_button(ui, "user", if self.creating { "Create account" } else { "Sign in" })
            })
            .inner;
        if let Some(needs) = self.form_needs().filter(|_| !ready && !self.busy()) {
            ui.label(RichText::new(needs).color(theme::palette(ui.ctx()).muted).small());
        }
        if self.creating && !self.own_server {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 0.;
                let muted = theme::palette(ui.ctx()).muted;
                ui.label(RichText::new("By creating an account you agree to the ").color(muted).small());
                ui.hyperlink_to(RichText::new("terms").small(), TERMS_URL);
                ui.label(RichText::new(" and the ").color(muted).small());
                ui.hyperlink_to(RichText::new("privacy policy").small(), PRIVACY_URL);
                ui.label(RichText::new(".").color(muted).small());
            });
        }
        if (go.clicked()
            || (entered.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))))
            && ready
        {
            let (email, password, create) = (
                self.email.trim().to_string(),
                self.password.clone(),
                self.creating,
            );
            let (name, company) = (self.name.trim().to_string(), self.company.trim().to_string());
            self.spawn("Signing in…", &ctx, move |cloud| {
                Done::Account(
                    cloud
                        .sign_up_as(&UreqHttp, &email, &password, &crate::sync::device_name(), create, &name, &company)
                        .map(|_| {
                            if create {
                                "Account created".to_string()
                            } else {
                                "Signed in".to_string()
                            }
                        }),
                )
            });
        }
        ui.horizontal_wrapped(|ui| {
            let switch = if self.creating { "I already have an account" } else { "New here? Create an account" };
            if ui.link(switch).clicked() {
                self.creating = !self.creating;
            }
            if !self.creating && ui.link("Forgot your password?").clicked() {
                self.reset = Some(false);
            }
        });
        let typed = self.email.trim().to_string();
        more(ui, &typed);
        if self.busy() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(self.stage);
            });
        }
        ui.add_space(6.);
        ui.separator();
        // Which server this is, always said. Its address and the other choice are folded away
        // until someone needs them; without a server yet (community edition) they are open.
        let shown = if !self.own_server {
            "LL Studio Cloud".to_string()
        } else if self.service.is_empty() {
            "your own, not set up yet".to_string()
        } else {
            self.service.trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/').to_string()
        };
        egui::CollapsingHeader::new(RichText::new(format!("Server: {shown}")).small())
            .id_salt("server")
            .default_open(self.own_server && self.service.is_empty())
            .show(ui, |ui| self.server_choice(ui));
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        let pal = theme::palette(ui.ctx());
        ui.separator();
        ui.horizontal(|ui| {
            ui.strong("Settings");
            if ui.button("Show the guide again").on_hover_text("A short walk through the real pages: new label, text, save, print").clicked() { self.usage.restart_guide = true; }
        });
        egui::CollapsingHeader::new("Privacy and usage data").id_salt("usage").show(ui, |ui| self.usage.settings_ui(ui));
        ui.horizontal(|ui| {
            ui.label(RichText::new("Suggestions or problems?").color(pal.muted));
            let subject =
                format!("LL Studio {} for {}", env!("CARGO_PKG_VERSION"), std::env::consts::OS).replace(' ', "%20");
            ui.hyperlink_to(
                SUPPORT_EMAIL,
                format!("mailto:{SUPPORT_EMAIL}?subject={subject}"),
            );
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("Like LL Studio?").color(pal.muted));
            ui.hyperlink_to("Write a short review", REVIEW_URL);
        });
    }

    fn page(&mut self, ui: &mut egui::Ui, library: &Library, more: &mut dyn FnMut(&mut egui::Ui, &str)) {
        let pal = theme::palette(ui.ctx());
        let ctx = ui.ctx().clone();
        let (signed_in, email, last) = (self.signed_in, self.account.clone(), self.last_sync);
        // Set by the gate for this frame only.
        let gate = std::mem::take(&mut self.in_gate);
        if !signed_in && gate {
            self.sign_in_form(ui, library, more);
            return;
        }
        if !signed_in {
            ui.add_space(6.);
            ui.label(
                RichText::new(if self.creating {
                    "Create an account"
                } else {
                    "Sign in"
                })
                .strong()
                .size(15.),
            );
            ui.label(RichText::new("One account keeps your labels, printers and print history the same on this PC and in LL Studio on your phone.").color(pal.muted));
            ui.add_space(6.);
            self.sign_in_form(ui, library, more);
            self.settings(ui);
            return;
        }
        ui.add_space(6.);
        ui.label(RichText::new(email).strong().size(15.));
        ui.label(RichText::new(self.plan.title()).color(pal.accent));
        ui.horizontal(|ui| {
            if self.busy() && !self.stage.is_empty() {
                ui.spinner();
                ui.label(RichText::new(self.stage).color(pal.muted));
            } else if last == 0 {
                ui.label(RichText::new("Not synced yet").color(pal.muted));
            } else {
                ui.label(RichText::new(format!("Last synced {}", ago(last))).color(pal.muted));
            }
        });
        ui.horizontal(|ui| {
            if ui
                .add_enabled_ui(!self.busy(), |ui| {
                    theme::primary_button(ui, Some("refresh"), "Sync now").on_hover_text(
                        "Send what changed here and fetch what changed on your other devices",
                    )
                })
                .inner
                .clicked()
            {
                self.sync_now(&ctx, library);
            }
            if theme::secondary_button(ui, Some("log-out"), "Sign out")
                .on_hover_text("Stop syncing on this PC; your labels stay here")
                .clicked()
                && !self.busy()
            {
                self.summary = None;
                self.spawn("Signing out…", &ctx, |cloud| {
                    Done::Account(
                        cloud
                            .sign_out(&UreqHttp)
                            .map(|_| "Signed out. Your labels stay on this PC.".to_string()),
                    )
                });
            }
        });
        self.change_password_form(ui, &ctx);
        self.settings(ui);
        if let Some(share) = &self.share {
            ui.add_space(8.);
            theme::section(ui, "Printers");
            let mut on = share.load(std::sync::atomic::Ordering::Relaxed);
            if theme::checkbox(ui, &mut on, if self.plan.in_team() { "Let my team print on this PC's printers" } else { "Let my other devices print on this PC's printers" })
                .on_hover_text(if self.plan.in_team() { "While LL Studio is open here, everyone in your team can print on the printers of this PC, from their phones and PCs. An owner or admin can restrict a printer under Shared items." } else { "While LL Studio is open here, your phone and other PCs signed in to this account can print on the printers of this PC" })
                .changed()
            {
                share.store(on, std::sync::atomic::Ordering::Relaxed);
            }
            ui.label(RichText::new("Printers on your other devices appear in the printer list of the Print tab, under “On your other devices”.").color(pal.muted).small());
        }
        ui.add_space(8.);
        theme::section(ui, "In the cloud");
        if let Some(counts) = self.summary.as_ref().and_then(|s| s["counts"].as_object()) {
            for (kind, label) in [
                ("template", "Labels"),
                ("printer", "Printers"),
                ("data", "Data files"),
                ("history", "Print history"),
            ] {
                let count = counts.get(kind).and_then(uint);
                let value = match count {
                    Some(n) if kind == "template" => Plan::of(n as u32, self.plan.templates),
                    Some(n) => n.to_string(),
                    None => "—".to_owned(),
                };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(label).color(pal.muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(value);
                    });
                });
            }
        } else {
            ui.label(RichText::new("Cloud totals are unavailable until sync completes.").color(pal.muted));
        }
        ui.add_space(4.);
        let team = self.plan.in_team();
        ui.label(RichText::new(if team {
            "Your team shares these labels, printers and data files. New labels are shared from the start; a label's cloud button under Mine keeps it on this PC. Print history and the theme are yours."
        } else if self.plan.sync {
            "Labels, printers, data files and print history are on every device you sign in on. A label's cloud button under Mine keeps it on this PC."
        } else {
            "Your plan keeps labels on this PC. Solo and up sync them between your devices."
        }).color(pal.muted).small());
        if self.plan.can_design && (self.plan.sync || team) {
            let mut here = self.cloud().keeps_new_here();
            if theme::checkbox(ui, &mut here, "Keep new labels on this PC only").on_hover_text("New labels stay here until you turn on their cloud button").changed() {
                let saved = self.cloud().keep_new_here(here);
                match saved {
                    Ok(()) => {
                        let shares = self.cloud().shares_new();
                        self.share_new = shares;
                    }
                    Err(e) => self.note = Some((e, true)),
                }
            }
        }
        let alone = library.entries().iter().filter(|m| !m.deleted && !m.cloud).count();
        if (team || self.plan.sync) && self.plan.can_design && alone > 0 {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("{alone} label{} only on this PC.", if alone == 1 { " is" } else { "s are" })).color(pal.muted).small());
                if ui.small_button(if team { "Share all with the team" } else { "Sync all of them" }).clicked() {
                    self.share_all = true;
                }
            });
        }
        ui.add_space(8.);
        theme::section(ui, "Printed recently, on any device");
        if self.history.is_empty() {
            ui.label(RichText::new("Nothing yet.").color(pal.muted));
        }
        for b in self.history.iter().take(40) {
            ui.label(format!(
                "{} · {}",
                b["name"].as_str().unwrap_or("Label"),
                b["printer"].as_str().unwrap_or("")
            ));
            ui.label(
                RichText::new(format!(
                    "{} · {}",
                    ago(uint(&b["time"]).unwrap_or(0)),
                    b["device"].as_str().unwrap_or("")
                ))
                .color(pal.muted)
                .small(),
            );
            ui.add_space(3.);
        }
        ui.separator();
        if self.confirm_delete {
            ui.horizontal(|ui| {
                ui.colored_label(pal.danger, "Delete the account and its cloud copies?");
                if ui
                    .button("Delete")
                    .on_hover_text("Labels on this PC stay")
                    .clicked()
                {
                    self.confirm_delete = false;
                    self.summary = None;
                    self.spawn("Deleting…", &ctx, |cloud| {
                        Done::Account(
                            cloud.delete_account(&UreqHttp).map(|_| {
                                "Account deleted. Your labels stay on this PC.".to_string()
                            }),
                        )
                    });
                }
                if ui.button("Keep").on_hover_text("Cancel").clicked() {
                    self.confirm_delete = false;
                }
            });
        } else if ui
            .link(RichText::new("Delete account…").color(pal.danger))
            .clicked()
        {
            self.confirm_delete = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn printers_convert_between_the_pc_and_phone_forms() {
        let net = direct::DirectPrinter {
            name: "Office".into(),
            address: "tcp://192.168.1.50:9100".into(),
        };
        let (id, body) = shared_printer(&net).unwrap();
        assert_eq!(
            (body["link"].as_str(), body["address"].as_str()),
            (Some("Tcp"), Some("192.168.1.50"))
        );
        assert!(id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        assert_eq!(
            local_address(&body).as_deref(),
            Some("tcp://192.168.1.50:9100")
        );
        let ble = json!({ "link": "Ble", "address": "AA:BB:CC:DD:EE:FF" });
        assert_eq!(
            local_address(&ble).as_deref(),
            Some("ble://AA:BB:CC:DD:EE:FF")
        );
        // Serial and USB printers belong to one machine.
        assert!(shared_printer(&direct::DirectPrinter {
            name: "COM".into(),
            address: "com://COM5?baud=9600".into()
        })
        .is_none());
        assert!(local_address(&json!({ "link": "Usb", "address": "1" })).is_none());
        assert!(local_address(&json!({ "link": "Classic", "address": "AA" })).is_none());
    }
}
