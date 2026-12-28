//! Cloud sync shared by the desktop and phone apps: one account, and the same labels,
//! printers, settings, data files and print history on every device signed in to it.
//!
//! Templates the user marks "keep in cloud" travel as their `.lsp` file. Everything else
//! is a small JSON document in a local store (`<dir>/store/<kind>/<id>.json`) that the
//! apps read and write through [`Cloud::put`], [`Cloud::get`] and [`Cloud::list`].
//!
//! A sync has three steps so the template library is never locked during network calls:
//! [`Cloud::outgoing`] (what changed here), [`Cloud::exchange`] (send it, fetch what
//! changed elsewhere) and [`Cloud::apply`] (store what arrived). [`Cloud::sync`] runs all
//! three. The newest change to a document wins.
//!
//! The service is Convex for now (`sync/` in this repository); only this file talks to it.
pub mod account;
#[cfg(feature = "lan")]
pub mod lan;
pub mod relay;

use crate::library::Library;
use crate::fonts::LabelFont;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

/// Kinds of document in the local store.
pub const PRINTER: &str = "printer";
pub const SETTINGS: &str = "settings";
pub const DATA: &str = "data";
pub const HISTORY: &str = "history";
const TEMPLATE: &str = "template";

/// Documents larger than this are uploaded as files rather than inline.
const INLINE_LIMIT: usize = 200_000;
const BATCH: usize = 25;

/// The network, supplied by each app (ureq on the desktop, Android's own HTTP stack on
/// the phone).
pub trait Http {
    fn post(&self, url: &str, content_type: &str, body: &[u8]) -> Result<Vec<u8>, String>;
    fn get(&self, url: &str) -> Result<Vec<u8>, String>;
    /// The files at these addresses, in their order; the first failure ends it.
    fn get_all(&self, urls: &[&str]) -> Result<Vec<Vec<u8>>, String> {
        urls.iter().map(|url| self.get(url)).collect()
    }
}

/// A whole number from the service. Convex sends every number as a float (`3.0`), so
/// `as_u64` alone reads them as missing.
pub fn uint(v: &Value) -> Option<u64> {
    v.as_u64()
        .or_else(|| v.as_f64().filter(|f| *f >= 0.0).map(|f| f.round() as u64))
}

/// This computer's name on the account: "PC FRONTDESK". Each is a print station of its own.
pub fn device_name() -> String {
    let name = std::env::var("COMPUTERNAME").ok().or_else(|| std::fs::read_to_string("/etc/hostname").ok());
    match name.as_deref().map(str::trim) {
        Some(n) if !n.is_empty() => format!("PC {n}"),
        _ if cfg!(windows) => "Windows PC".into(),
        _ => "Linux PC".into(),
    }
}

/// What tells this computer or phone from others with the same name, as a print station: the
/// same for everyone who signs in on it and after installing again. A computer has a number of
/// its own, which never leaves it: only a one-way hash with its name does. A phone keeps a
/// random one in `dir` (left out of Android's backups, so a copied phone gets its own).
pub fn station_id(dir: &Path) -> Option<String> {
    if let Some(machine) = machine_number() {
        return Some(short_hash(&format!("LL Studio print station\n{machine}\n{}", device_name())));
    }
    let file = dir.join("station");
    let kept = std::fs::read_to_string(&file).unwrap_or_default();
    if kept.len() == 32 && kept.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Some(kept);
    }
    // The standard library seeds this from the system's random numbers.
    let random = || std::hash::BuildHasher::hash_one(&std::collections::hash_map::RandomState::new(), now_ms());
    let new = short_hash(&format!("{}\n{}\n{}", crate::telemetry::random_id(), random(), random()));
    // Without a place to keep it, each start would be another station.
    std::fs::create_dir_all(dir).and_then(|_| std::fs::write(&file, &new)).ok().map(|_| new)
}

/// 32 hexadecimal digits of the text's SHA-256.
pub fn short_hash(text: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(text.as_bytes())[..16].iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(windows)]
fn machine_number() -> Option<String> {
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(key: isize, sub: *const u16, name: *const u16, flags: u32, kind: *mut u32, data: *mut u16, bytes: *mut u32) -> i32;
    }
    const LOCAL_MACHINE: isize = 0x8000_0002_u32 as i32 as isize;
    const TEXT: u32 = 2;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (key, name) = (wide(r"SOFTWARE\Microsoft\Cryptography"), wide("MachineGuid"));
    let mut text = [0u16; 128];
    let mut bytes = std::mem::size_of_val(&text) as u32;
    // SAFETY: both names end in 0, and `bytes` is the size of the buffer that is written.
    let found = unsafe { RegGetValueW(LOCAL_MACHINE, key.as_ptr(), name.as_ptr(), TEXT, std::ptr::null_mut(), text.as_mut_ptr(), &mut bytes) } == 0;
    let end = text.iter().position(|c| *c == 0).unwrap_or(text.len());
    (found && end > 0).then(|| String::from_utf16_lossy(&text[..end]))
}

#[cfg(not(windows))]
fn machine_number() -> Option<String> {
    let id = std::fs::read_to_string("/etc/machine-id").or_else(|_| std::fs::read_to_string("/var/lib/dbus/machine-id")).ok()?;
    let id = id.trim();
    (id.len() >= 32).then(|| id.to_string())
}

/// Where the Windows app keeps its account and sync state (`LABEL_STUDIO_CLOUD` overrides).
pub fn desktop_folder() -> PathBuf {
    if let Some(dir) = std::env::var_os("LABEL_STUDIO_CLOUD") {
        return dir.into();
    }
    let base = crate::paths::local_data_or_temp();
    base.join("Label Studio").join("Cloud")
}

/// LL Studio Cloud, the hosted service. Every edition may sign in to it; the community
/// edition asks first whether to use it or a server of your own. New accounts there start
/// a 14-day trial and then keep the free plan.
pub const CLOUD_SERVICE: &str = "https://api.p2label.com";

/// The service a build connects to by default: `LL_SYNC_URL` at build time (official
/// builds set their cloud), else none: the community edition asks for a server.
pub fn default_service() -> String {
    option_env!("LL_SYNC_URL").unwrap_or("").trim().trim_end_matches('/').to_string()
}

/// Address of the sync service: `LABEL_STUDIO_SYNC_URL`, else the build's default.
pub fn service_url() -> String {
    std::env::var("LABEL_STUDIO_SYNC_URL")
        .ok()
        .filter(|u| !u.trim().is_empty())
        .map(|u| u.trim().trim_end_matches('/').to_string())
        .unwrap_or_else(default_service)
}

/// Where a service's HTTP routes live (sign-in pages, the Print API, webhooks from shops):
/// Convex Cloud serves them on `.convex.site`, a self-hosted Convex on the next port
/// (3210 → 3211), and LL Studio Cloud on the same address.
pub fn site_url(service: &str) -> String {
    let s = service.trim_end_matches('/');
    if let Some(head) = s.strip_suffix(".convex.cloud") {
        return format!("{head}.convex.site");
    }
    if let Some((head, port)) = s.rsplit_once(':') {
        if let Ok(p) = port.parse::<u16>() {
            if p == 3210 {
                return format!("{head}:3211");
            }
        }
    }
    s.to_string()
}

/// A server address as typed: trimmed, with a scheme (http for local addresses, else https).
pub fn normalize_server(input: &str) -> Result<String, String> {
    let t = input.trim().trim_end_matches('/');
    if t.is_empty() {
        return Err("Enter the server's address".into());
    }
    let with_scheme = if t.contains("://") {
        t.to_string()
    } else {
        let local = t.starts_with("localhost") || t.starts_with("127.") || t.starts_with("10.") || t.starts_with("192.168.") || t.starts_with("172.") || t.ends_with(".local") || t.contains(":3210");
        format!("{}://{t}", if local { "http" } else { "https" })
    };
    if !(with_scheme.starts_with("http://") || with_scheme.starts_with("https://")) || with_scheme.contains(char::is_whitespace) {
        return Err("That is not a web address".into());
    }
    Ok(with_scheme)
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
struct Entry {
    /// When it last changed here or elsewhere (ms).
    updated: u64,
    #[serde(default)]
    deleted: bool,
    /// Changed here since the cloud last had it.
    #[serde(default)]
    dirty: bool,
}

#[derive(Serialize, Deserialize, Default)]
struct State {
    /// The server this device uses, when not the build's default (a self-hosted one).
    #[serde(default)]
    server: String,
    #[serde(default)]
    token: String,
    #[serde(default)]
    email: String,
    /// Revision of the newest change already fetched.
    #[serde(default)]
    cursor: u64,
    /// Initial sync of a previously unbound device.
    #[serde(default)]
    resend_labels: bool,
    /// Survives sign-out, without retaining the signed-out email in plain text.
    #[serde(default)]
    owner: String,
    #[serde(default)]
    account_id: String,
    /// Remain pull-only until the library has durably detached the old account.
    #[serde(default)]
    detach: bool,
    #[serde(default)]
    last_sync: u64,
    /// Keyed "kind/id".
    #[serde(default)]
    entries: BTreeMap<String, Entry>,
    /// The cloud revision of each label as this device last saw it, sent with an upload so
    /// the service refuses to overwrite a change made elsewhere meanwhile.
    #[serde(default)]
    revs: BTreeMap<String, u64>,
    /// The workspace this device is in step with ("organization:role"), "" before the first
    /// sync with one, and the newest revision fetched from it.
    #[serde(default)]
    scope: String,
    #[serde(default)]
    team_cursor: u64,
    /// The server that workspace is on, and whether other people share it.
    #[serde(default)]
    scope_server: String,
    #[serde(default)]
    team: bool,
    /// The person wants new labels to stay on this device until they say otherwise.
    #[serde(default)]
    keep_new_here: bool,
}

/// Labels, printers and data files belong to the organization (`workspace:*` on the
/// service); settings and print history to the person (`sync:*`).
fn in_workspace(kind: &str) -> bool {
    kind == TEMPLATE || kind == PRINTER || kind == DATA
}

/// The organization in a scope ("organization:role").
fn org_of(scope: &str) -> &str {
    scope.rsplit_once(':').map_or(scope, |(org, _)| org)
}

pub struct Cloud {
    dir: PathBuf,
    url: String,
    state: State,
    session: u64,
}

// Work prepared under a different login or Cloud instance must never be
// delivered using the current token. This generation stays in process only.
fn next_session() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// One change to send.
#[derive(Debug)]
pub struct Outgoing {
    session: u64,
    kind: String,
    id: String,
    updated: u64,
    deleted: bool,
    keep: bool,
    payload: Option<Vec<u8>>,
    /// Template revision this upload carries.
    revision: u64,
}

/// One change that arrived.
#[derive(Debug)]
pub struct Incoming {
    kind: String,
    id: String,
    updated: u64,
    deleted: bool,
    keep: bool,
    payload: Option<Vec<u8>>,
    /// Restricted by the team's owner or an admin: the copy here goes, edited or not.
    gone: bool,
}

/// What [`Cloud::exchange`] learned, for [`Cloud::apply`].
#[derive(Default, Debug)]
pub struct Exchange {
    session: u64,
    incoming: Vec<Incoming>,
    /// Templates the cloud accepted: (id, revision; 0 = no longer held).
    accepted: Vec<(String, u64)>,
    sent: usize,
    cursor: u64,
    pub problems: Vec<String>,
    /// Cloud revisions seen for labels: (id, revision).
    revs: Vec<(String, u64)>,
    /// The workspace synced with, when the service has one.
    workspace: Option<Workspace>,
}

/// The team's workspace as one sync saw it.
#[derive(Default, Debug)]
struct Workspace {
    account_id: String,
    scope: String,
    cursor: u64,
    team: bool,
    /// Everything in it ("kind/id"), after a full fetch because the account changed team or
    /// role: what this device got from the last one and is not here goes.
    all: Option<HashSet<String>>,
}

#[derive(Default, Debug, Clone, PartialEq)]
pub struct Report {
    pub sent: usize,
    pub received: usize,
    /// Kinds whose local documents changed ("template", "printer", …).
    pub changed: Vec<String>,
    /// Templates actually replaced on disk by this exchange.
    pub updated_labels: Vec<String>,
    /// Saved printers that were deleted or restricted elsewhere, as they were.
    pub removed_printers: Vec<Value>,
    /// The account's team or role changed: the plan should be asked for again.
    pub team_changed: bool,
    pub problems: Vec<String>,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// File-name-safe form of a document id.
fn safe(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// A Convex "optimistic concurrency" give-up (the mutation changed nothing).
fn busy(reply: &Value) -> bool {
    reply["code"] == "OptimisticConcurrencyControlFailure"
        || reply["errorMessage"].as_str().is_some_and(|m| m.contains("OptimisticConcurrencyControlFailure"))
}

/// Sign-up and sign-in before the address is confirmed: the account waits for the emailed link.
pub const VERIFY_EMAIL: &str = "Check your inbox: we sent you a link to confirm your email. Open it, then sign in here.";

/// The server does not know a call: it is older than the app.
pub const NOT_THERE_YET: &str = "This server is older than the app and does not have this yet. Update the server, then try again.";

/// Words for a fault inside the server. Its own message is never shown as it is: it repeats
/// what was sent, a password included.
fn fault(message: &str) -> String {
    // The caller may do without what an older server does not have yet.
    if message.contains("Could not find public function") {
        return NOT_THERE_YET.into();
    }
    if message.contains("ArgumentValidationError") {
        return "This server is older than the app and does not understand it. Update the server, then try again. Nothing was changed.".into();
    }
    let id = message
        .split_once("Request ID: ")
        .and_then(|(_, rest)| rest.split(']').next())
        .filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric()));
    match id {
        Some(id) => format!("The sync service had a problem. Try again in a moment. (Request ID {id})"),
        None => "The sync service had a problem. Try again in a moment.".into(),
    }
}

fn friendly(code: &str) -> String {
    // “<device> already has <n> prints waiting.”
    let waiting = |s: &str| {
        let parts = s.strip_suffix(" prints waiting.").and_then(|s| s.rsplit_once(" already has "));
        parts.is_some_and(|(device, n)| (1..=80).contains(&device.chars().count()) && !device.contains(['\n', '{', '"']) && n.parse::<u16>().is_ok())
    };
    match code {
        "signed_out" => "You are signed out. Sign in again to sync.",
        "wrong_login" => "That email and password do not match an account.",
        "email_taken" => "An account with this email already exists. Sign in instead.",
        "verify_email" => VERIFY_EMAIL,
        "bad_email" => "That does not look like an email address.",
        "weak_password" => "Use a password of at least 8 characters.",
        "locked" => "Too many wrong passwords. Try again in 15 minutes.",
        "signups_closed" => "This server takes new accounts by invitation only. Ask its owner to invite this address.",
        "no_email" => "This server cannot send email, so ask its owner to reset your password.",
        "account_disabled" => "This account is suspended. Ask the server's owner.",
        "sso_required" => "Your organization signs in with single sign-on. Use \"Continue with single sign-on\".",
        "scope" => "Your team or role changed just now. Sync again.",
        "not_found" => "That item is no longer there. Refresh and try again.",
        "sso_expired" => "The single sign-on took too long. Start again.",
        "sso_failed" => "Single sign-on did not work. Try again, or ask your administrator.",
        other if account::friendly(other).is_some() => account::friendly(other).unwrap_or_default(),
        // The sentences the service writes for people (relay.ts), and no others.
        "That printer is no longer offered by the other device." | "Remote print selection is too large. Select fewer pages." | "No such print." => code,
        other if waiting(other) => return other.to_string(),
        // A short code helps support; anything else is not for the screen.
        other if other.len() <= 40 && other.chars().all(|c| c.is_ascii_alphanumeric() || "_:-".contains(c)) => return format!("The sync service refused this ({other})."),
        _ => return "The sync service refused this. Try again, or write to support.".into(),
    }
    .to_string()
}

impl Cloud {
    pub fn open(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        let state = std::fs::read(dir.join("sync.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let mut cloud = Self { dir, url: service_url(), state, session: next_session() };
        cloud.come_back_from(option_env!("LL_SYNC_PREVIOUS_URL").unwrap_or(""));
        if !cloud.state.server.is_empty() && std::env::var("LABEL_STUDIO_SYNC_URL").is_err() {
            cloud.url = cloud.state.server.clone();
        }
        if cloud.signed_in() {
            let owner = cloud.owner_key();
            if !cloud.state.owner.is_empty() && cloud.state.owner != owner {
                // An override of the server must not carry a live session to another service.
                let _ = cloud.forget();
            } else {
                cloud.state.owner = owner;
            }
        }
        cloud
    }

    /// A server whose accounts moved to the build's default (LL_SYNC_PREVIOUS_URL): a device
    /// still set to it comes back to the default and stays signed in, because the move kept
    /// its session. Any other chosen server is left alone.
    fn come_back_from(&mut self, moved: &str) {
        let moved = moved.trim().trim_end_matches('/');
        if moved.is_empty() || self.state.server.trim_end_matches('/') != moved {
            return;
        }
        self.state.server.clear();
        // The publisher explicitly migrated these sessions to the default service.
        if self.signed_in() {
            self.state.owner = self.owner_key();
        }
        let _ = self.save();
    }

    /// The service this device talks to ("" when none is chosen yet).
    pub fn service(&self) -> &str {
        &self.url
    }

    /// Whether this device uses a server other than the build's default.
    pub fn custom_server(&self) -> bool {
        !self.state.server.is_empty()
    }

    /// Chooses the server (signed out only); "" goes back to the build's default.
    pub fn set_server(&mut self, server: &str) -> Result<(), String> {
        if self.signed_in() {
            return Err("Sign out first".into());
        }
        let server = if server.trim().is_empty() { String::new() } else { normalize_server(server)? };
        self.url = if server.is_empty() { service_url() } else { server.clone() };
        self.state.server = server;
        self.save()
    }

    /// Uses a session made another way (single sign-on in the browser, for example).
    pub fn adopt_session(&mut self, token: &str, email: &str) -> Result<(), String> {
        if token.len() < 32 {
            return Err("The sign-in did not give a session".into());
        }
        self.state.token = token.to_string();
        self.state.email = email.to_string();
        self.start_over();
        self.save()
    }

    fn owner_key(&self) -> String {
        use sha2::{Digest, Sha256};
        let key = format!("{}\n{}", self.url.trim_end_matches('/'), self.state.email.trim().to_lowercase());
        format!("{:x}", Sha256::digest(key.as_bytes()))
    }

    fn change_owner(&mut self) {
        self.state.detach = true;
        self.state.resend_labels = false;
        self.state.account_id.clear();
        self.state.last_sync = 0;
        self.state.cursor = 0;
        self.state.team_cursor = 0;
        self.state.revs.clear();
        for entry in self.state.entries.values_mut() {
            entry.dirty = false;
        }
        if !self.state.team {
            self.state.scope.clear();
        }
    }

    fn start_over(&mut self) {
        self.session = next_session();
        let owner = self.owner_key();
        // Older signed-out clients did not retain an owner. Never infer consent
        // from an existing workspace or a previous successful sync.
        let first = self.state.owner.is_empty() && self.state.scope.is_empty() && self.state.last_sync == 0;
        if !first && self.state.owner != owner {
            self.change_owner();
        }
        self.state.owner = owner;
        self.state.cursor = 0;
        self.state.team_cursor = 0;
        self.state.resend_labels = first && !self.state.detach;
    }

    /// Changes the password; the account's other devices are signed out.
    pub fn change_password(&self, http: &dyn Http, current: &str, new: &str) -> Result<(), String> {
        self.call(http, "action", "auth:changePassword", json!({ "token": self.state.token, "current": current, "password": new }))
            .map(|_| ())
    }

    /// Asks the server to email a reset code (`no_email` when it cannot send email).
    pub fn request_reset(&self, http: &dyn Http, email: &str) -> Result<(), String> {
        self.call(http, "action", "auth:requestReset", json!({ "email": email })).map(|_| ())
    }

    /// Sets a new password with an emailed code, then signs in with it.
    pub fn reset_password(&mut self, http: &dyn Http, email: &str, code: &str, password: &str, device: &str) -> Result<(), String> {
        self.call(http, "action", "auth:resetPassword", json!({ "email": email, "code": code, "password": password }))?;
        self.sign_in(http, email, password, device, false)
    }

    fn save(&self) -> Result<(), String> {
        let json = serde_json::to_vec(&self.state).map_err(|e| e.to_string())?;
        crate::formats::write_atomic(&self.dir.join("sync.json"), &json)
    }

    fn path(&self, kind: &str, id: &str) -> PathBuf {
        self.dir
            .join("store")
            .join(safe(kind))
            .join(format!("{}.json", safe(id)))
    }

    pub fn signed_in(&self) -> bool {
        !self.state.token.is_empty()
    }

    /// This device's session, when signed in.
    pub fn session_token(&self) -> Option<&str> {
        (!self.state.token.is_empty()).then_some(self.state.token.as_str())
    }

    pub fn email(&self) -> Option<&str> {
        self.signed_in().then_some(self.state.email.as_str())
    }

    /// When the last successful sync finished (ms since 1970), 0 if never.
    pub fn last_sync(&self) -> u64 {
        self.state.last_sync
    }

    // ---------------- the service ----------------

    fn call(&self, http: &dyn Http, kind: &str, path: &str, args: Value) -> Result<Value, String> {
        self.public().call(http, kind, path, args)
    }
}

/// The service's address, for questions that need no account: they can take their time
/// without holding the account.
pub struct Public {
    url: String,
}

impl Public {
    pub fn call(&self, http: &dyn Http, kind: &str, path: &str, args: Value) -> Result<Value, String> {
        if self.url.is_empty() {
            return Err("Choose a server first (Account › Server)".into());
        }
        let body = json!({ "path": path, "args": args, "format": "json" }).to_string();
        let mut attempt = 0;
        let reply = loop {
            let raw = http
                .post(
                    &format!("{}/api/{kind}", self.url),
                    "application/json",
                    body.as_bytes(),
                )
                .map_err(|e| format!("Could not reach the sync service: {e}"))?;
            let reply: Value = serde_json::from_slice(&raw)
                .map_err(|_| "The sync service gave an unreadable answer".to_string())?;
            // Convex gives up on a mutation when other calls of the same account kept
            // changing what it read (several devices syncing at once). Nothing was
            // written then, so trying again shortly is safe.
            attempt += 1;
            if busy(&reply) && attempt < 4 {
                std::thread::sleep(std::time::Duration::from_millis(150 * attempt));
                continue;
            }
            break reply;
        };
        if reply["status"] == "success" {
            return Ok(reply["value"].clone());
        }
        if busy(&reply) {
            return Err("The sync service is busy with your other devices. Try again in a moment.".into());
        }
        Err(match reply["errorData"].as_str() {
            Some(code) => friendly(code),
            None => fault(reply["errorMessage"].as_str().unwrap_or_default()),
        })
    }
}

impl Cloud {
    pub fn public(&self) -> Public {
        Public { url: self.url.clone() }
    }

    /// Signs in (`create`: makes the account first). Everything already on this device
    /// is then sent on the next sync, and merged with what the account holds.
    pub fn sign_in(
        &mut self,
        http: &dyn Http,
        email: &str,
        password: &str,
        device: &str,
        create: bool,
    ) -> Result<(), String> {
        self.sign_up_as(http, email, password, device, create, "", "")
    }

    /// Signs in, or (`create`) makes the account first with the person's name and company.
    /// A new account may first have to confirm its email: that answer is [`VERIFY_EMAIL`].
    #[allow(clippy::too_many_arguments)]
    pub fn sign_up_as(
        &mut self,
        http: &dyn Http,
        email: &str,
        password: &str,
        device: &str,
        create: bool,
        name: &str,
        company: &str,
    ) -> Result<(), String> {
        let path = if create { "auth:signUp" } else { "auth:signIn" };
        let mut args = json!({ "email": email, "password": password, "device": device });
        if create {
            if !name.trim().is_empty() {
                args["name"] = json!(name.trim());
            }
            if !company.trim().is_empty() {
                args["company"] = json!(company.trim());
            }
        }
        let reply = self.call(http, "action", path, args)?;
        self.state.token = reply["token"]
            .as_str()
            .ok_or("The sync service did not sign you in")?
            .to_string();
        self.state.email = reply["email"].as_str().unwrap_or(email).to_string();
        self.start_over();
        self.save()
    }

    /// Signs this device out. Labels and settings stay on it.
    pub fn sign_out(&mut self, http: &dyn Http) -> Result<(), String> {
        if self.signed_in() {
            let _ = self.call(
                http,
                "mutation",
                "accounts:signOut",
                json!({ "token": self.state.token }),
            );
        }
        self.forget()
    }

    fn forget(&mut self) -> Result<(), String> {
        self.session = next_session();
        // The plan and the account's LAN key go with the account.
        let _ = std::fs::remove_file(self.dir.join("plan.json"));
        self.state.token.clear();
        self.state.email.clear();
        self.state.cursor = 0;
        self.save()
    }

    /// Deletes the account and its cloud copies. This device keeps its labels.
    pub fn delete_account(&mut self, http: &dyn Http) -> Result<(), String> {
        loop {
            let reply = self.call(
                http,
                "mutation",
                "accounts:deleteAccount",
                json!({ "token": self.state.token }),
            )?;
            if reply["done"].as_bool().unwrap_or(true) {
                break;
            }
        }
        self.forget()
    }

    /// What the account holds: `{ email, counts: {kind: n}, bytes, maxTemplates }`.
    pub fn summary(&self, http: &dyn Http) -> Result<Value, String> {
        self.call(
            http,
            "query",
            "sync:summary",
            json!({ "token": self.state.token }),
        )
    }

    // ---------------- the local store ----------------

    /// Stores a document. Returns whether it changed.
    pub fn put(&mut self, kind: &str, id: &str, body: &Value) -> Result<bool, String> {
        let path = self.path(kind, id);
        let text = body.to_string();
        if std::fs::read_to_string(&path).is_ok_and(|old| old == text) {
            return Ok(false);
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        crate::formats::write_atomic(&path, text.as_bytes())?;
        self.state.entries.insert(
            format!("{kind}/{id}"),
            Entry {
                updated: now_ms(),
                deleted: false,
                dirty: true,
            },
        );
        self.save()?;
        Ok(true)
    }

    pub fn remove(&mut self, kind: &str, id: &str) -> Result<(), String> {
        let _ = std::fs::remove_file(self.path(kind, id));
        if let Some(e) = self.state.entries.get_mut(&format!("{kind}/{id}")) {
            *e = Entry {
                updated: now_ms(),
                deleted: true,
                dirty: true,
            };
        }
        self.save()
    }

    pub fn get(&self, kind: &str, id: &str) -> Option<Value> {
        let live = self
            .state
            .entries
            .get(&format!("{kind}/{id}"))
            .is_some_and(|e| !e.deleted);
        live.then(|| std::fs::read(self.path(kind, id)).ok())
            .flatten()
            .and_then(|b| serde_json::from_slice(&b).ok())
    }

    /// Documents of one kind as `(id, body)`, newest change first.
    pub fn list(&self, kind: &str) -> Vec<(String, Value)> {
        let prefix = format!("{kind}/");
        let mut found: Vec<(u64, String, Value)> = self
            .state
            .entries
            .iter()
            .filter(|(k, e)| k.starts_with(&prefix) && !e.deleted)
            .filter_map(|(k, e)| {
                let id = &k[prefix.len()..];
                Some((e.updated, id.to_string(), self.get(kind, id)?))
            })
            .collect();
        found.sort_by(|a, b| b.0.cmp(&a.0));
        found.into_iter().map(|(_, id, v)| (id, v)).collect()
    }

    // ---------------- syncing ----------------

    /// Step 1: everything that changed on this device since the cloud last had it.
    pub fn outgoing(&self, library: &Library) -> Vec<Outgoing> {
        self.collect_outgoing(library, None)
    }

    /// A save should never publish another pending label, printer or settings change.
    /// Use the same session, sharing, revision and conflict checks as a regular sync.
    pub fn saved_label(&self, library: &Library, id: &str) -> Vec<Outgoing> {
        // The first complete exchange must account for every previously shared
        // label before apply() clears the migration flag.
        if self.state.resend_labels {
            return Vec::new();
        }
        self.collect_outgoing(library, Some(id))
    }

    fn collect_outgoing(&self, library: &Library, only: Option<&str>) -> Vec<Outgoing> {
        let mut out = Vec::new();
        if !self.signed_in() || self.state.detach || library.check_current().is_err() {
            return out;
        }
        let fresh = self.state.resend_labels;
        for m in library.entries() {
            if only.is_some_and(|id| id != m.id || m.deleted || !m.cloud) {
                continue;
            }
            let updated = Library::stamp_of(m);
            let change = |deleted: bool, keep: bool, payload: Option<Vec<u8>>| Outgoing {
                session: self.session,
                kind: TEMPLATE.into(),
                id: m.id.clone(),
                updated,
                deleted,
                keep,
                payload,
                revision: m.revision,
            };
            if m.deleted {
                if !fresh && m.synced != 0 && m.synced != m.revision {
                    out.push(change(true, false, None));
                }
            } else if !m.cloud {
                if !fresh && m.synced != 0 {
                    out.push(change(true, true, None));
                }
            } else if fresh || m.synced != m.revision {
                if let Ok(bytes) = std::fs::read(library.project_path(&m.id)) {
                    out.push(change(false, false, Some(bytes)));
                }
            }
        }
        if only.is_some() {
            return out;
        }
        for (key, e) in self.state.entries.iter().filter(|(_, e)| e.dirty) {
            let Some((kind, id)) = key.split_once('/') else {
                continue;
            };
            let payload = (!e.deleted)
                .then(|| std::fs::read(self.path(kind, id)).ok())
                .flatten();
            if !e.deleted && payload.is_none() {
                continue;
            }
            out.push(Outgoing {
                session: self.session,
                kind: kind.into(),
                id: id.into(),
                updated: e.updated,
                deleted: e.deleted,
                keep: false,
                payload,
                revision: 0,
            });
        }
        out
    }

    fn upload(&self, http: &dyn Http, bytes: &[u8]) -> Result<Value, String> {
        let url = self.call(
            http,
            "mutation",
            "sync:uploadUrl",
            json!({ "token": self.state.token }),
        )?;
        let reply = http.post(
            url.as_str().ok_or("No upload address")?,
            "application/octet-stream",
            bytes,
        )?;
        let reply: Value =
            serde_json::from_slice(&reply).map_err(|_| "Upload failed".to_string())?;
        Ok(reply["storageId"].clone())
    }

    /// Which workspace the account is in, and moves what it synced before into it. None on
    /// a server from before workspaces: everything then syncs as the person's own.
    fn open_workspace(&self, http: &dyn Http) -> Result<Option<Workspace>, String> {
        // Each call moves up to 50 documents of each kind of source.
        for _ in 0..2000 {
            let reply = match self.call(http, "mutation", "workspace:open", json!({ "token": self.state.token })) {
                Err(e) if e == NOT_THERE_YET => return Ok(None),
                other => other?,
            };
            if !reply["more"].as_bool().unwrap_or(false) {
                return Ok(Some(Workspace {
                    account_id: reply["accountId"].as_str().unwrap_or_default().to_string(),
                    scope: reply["scope"].as_str().unwrap_or("").to_string(),
                    team: reply["team"].as_bool().unwrap_or(false),
                    ..Default::default()
                }));
            }
        }
        Err("Moving your labels to the team did not finish. Sync again.".into())
    }

    /// A single incremental read for active devices. Empty reads neither rewrite
    /// sync.json nor fetch plans, summaries, printer lists or individual files.
    pub fn receive_changes(&mut self, http: &dyn Http) -> Result<Option<Exchange>, String> {
        if !self.signed_in() {
            return Ok(None);
        }
        // Complete initial migration and account checks through the normal sync.
        if self.state.detach || self.state.resend_labels || self.state.last_sync == 0 {
            return Ok(None);
        }
        let mut result = Exchange {
            session: self.session,
            cursor: self.state.cursor,
            ..Default::default()
        };
        let mine = HashSet::new();
        if self.state.scope.is_empty() {
            result.cursor = self.pull(http, None, json!({}), self.state.cursor, &mine, &mut result)?;
            if result.cursor == self.state.cursor { return Ok(None); }
        } else {
            let scope = self.state.scope.clone();
            let cursor = match self.pull(http, Some(&scope), json!({}), self.state.team_cursor, &mine, &mut result) {
                Err(e) if e == friendly("scope") => return self.exchange(http, Vec::new()).map(Some),
                other => other?,
            };
            if cursor == self.state.team_cursor { return Ok(None); }
            result.workspace = Some(Workspace { scope, cursor, team: self.state.team, ..Default::default() });
        }
        Ok(Some(result))
    }

    /// Step 2: sends `outgoing`, then fetches what changed on other devices. Touches no
    /// local files other than the sync state.
    pub fn exchange(
        &mut self,
        http: &dyn Http,
        outgoing: Vec<Outgoing>,
    ) -> Result<Exchange, String> {
        if !self.signed_in() {
            return Err("Sign in to sync".into());
        }
        if outgoing.iter().any(|o| o.session != self.session) {
            return Err("The signed-in account changed. Sync again.".into());
        }
        let workspace = self.open_workspace(http)?;
        if let Some(w) = &workspace {
            // Also distinguish a deleted and recreated account with the same email.
            if !w.account_id.is_empty() {
                if !self.state.account_id.is_empty() && self.state.account_id != w.account_id {
                    self.change_owner();
                }
                self.state.account_id = w.account_id.clone();
            }
        }
        let outgoing = if self.state.detach { Vec::new() } else { outgoing };
        let mut result = Exchange {
            session: self.session,
            cursor: self.state.cursor,
            ..Default::default()
        };
        let Some(mut workspace) = workspace else {
            let mine = self.push(http, &outgoing, None, &mut result)?;
            result.cursor = self.pull(http, None, json!({}), result.cursor, &mine, &mut result)?;
            self.save()?;
            return Ok(result);
        };
        let (shared, own): (Vec<_>, Vec<_>) = outgoing.into_iter().partition(|o| in_workspace(&o.kind));
        let known = !self.state.scope.is_empty();
        let moved = known && org_of(&self.state.scope) != org_of(&workspace.scope);
        if !known || moved {
            // Revisions seen so far were another workspace's numbers.
            self.state.revs.clear();
        }
        // Changes to the last team's items are not this team's: `apply` deals with them.
        let mine = if moved { HashSet::new() } else { self.push(http, &shared, Some(&workspace.scope), &mut result)? };
        // Another team or role, or signed in again: fetch everything, so what is gone shows.
        let whole = known && (self.state.scope != workspace.scope || self.state.team_cursor == 0);
        let from = if whole || !known { 0 } else { self.state.team_cursor };
        let before = result.incoming.len();
        workspace.cursor = self.pull(http, Some(&workspace.scope), json!({}), from, &mine, &mut result)?;
        if whole {
            let sent = shared.iter().filter(|o| !moved && !o.deleted).map(|o| format!("{}/{}", o.kind, o.id));
            let there = result.incoming[before..].iter().filter(|d| !d.deleted).map(|d| format!("{}/{}", d.kind, d.id));
            workspace.all = Some(there.chain(sent).collect());
        }
        let mine = self.push(http, &own, None, &mut result)?;
        result.cursor = self.pull(http, None, json!({ "own": true }), result.cursor, &mine, &mut result)?;
        result.workspace = Some(workspace);
        self.save()?;
        Ok(result)
    }

    /// Sends changes to the workspace `scope`, or (None) as the person's own. Returns their
    /// revisions, which the fetch after this skips.
    fn push(&mut self, http: &dyn Http, outgoing: &[Outgoing], scope: Option<&str>, result: &mut Exchange) -> Result<HashSet<u64>, String> {
        let mut mine = HashSet::new();
        // The service before plans existed rejects `base`; it is known to be newer once
        // it has answered a plan check.
        let conflicts_checked = scope.is_some() || self.dir.join("plan.json").exists();
        for batch in outgoing.chunks(BATCH) {
            let mut docs = Vec::new();
            for o in batch {
                let mut doc = json!({ "kind": o.kind, "id": o.id, "updated": o.updated, "deleted": o.deleted });
                if o.keep {
                    doc["keep"] = json!(true);
                }
                if conflicts_checked && o.kind == TEMPLATE && !o.deleted {
                    if let Some(rev) = self.state.revs.get(&o.id) {
                        doc["base"] = json!(rev);
                    }
                }
                match &o.payload {
                    Some(bytes) if o.kind == TEMPLATE || bytes.len() > INLINE_LIMIT => {
                        doc["storageId"] = self.upload(http, bytes)?
                    }
                    Some(bytes) => doc["body"] = json!(String::from_utf8_lossy(bytes)),
                    None => {}
                }
                docs.push(doc);
            }
            let mut args = json!({ "token": self.state.token, "docs": docs });
            let path = match scope {
                Some(scope) => {
                    args["scope"] = json!(scope);
                    "workspace:push"
                }
                None => "sync:push",
            };
            let reply = self.call(http, "mutation", path, args)?;
            for (o, r) in batch.iter().zip(reply["results"].as_array().into_iter().flatten()) {
                let rev = uint(&r["rev"]).unwrap_or(0);
                if r["status"] == "ok" {
                    mine.insert(rev);
                }
                self.sent(o, r["status"].as_str().unwrap_or(""), rev, result);
            }
        }
        Ok(mine)
    }

    /// What the service answered to one change.
    fn sent(&mut self, o: &Outgoing, status: &str, rev: u64, result: &mut Exchange) {
        let mut once = |starts: &str, text: String| {
            if !result.problems.iter().any(|p| p.starts_with(starts)) {
                result.problems.push(text);
            }
        };
        match status {
            "ok" => {
                result.sent += 1;
                if o.kind == TEMPLATE {
                    result.revs.push((o.id.clone(), rev));
                    result.accepted.push((o.id.clone(), if o.keep { 0 } else { o.revision }));
                } else if let Some(e) = self.state.entries.get_mut(&format!("{}/{}", o.kind, o.id)) {
                    // Unless it changed again while this was being sent.
                    if e.updated == o.updated {
                        e.dirty = false;
                    }
                }
            }
            // Stale: a newer copy exists; the fetch after this brings it. Conflict: changed
            // on another device meanwhile; the fetch brings that version, and this device's
            // edits are kept as a copy (see `apply`).
            "stale" | "conflict" => {}
            // Restricted by an admin: this device's copy goes.
            "hidden" => result.incoming.push(Incoming {
                kind: o.kind.clone(),
                id: o.id.clone(),
                updated: o.updated,
                deleted: true,
                keep: false,
                payload: None,
                gone: true,
            }),
            "plan" => once("Cloud sync is part", "Cloud sync is part of the Solo plan and up. Your labels stay on this device, and what is already in the cloud stays there.".into()),
            "role" if o.kind == TEMPLATE => once("Print-only", "Print-only members cannot save labels to the cloud.".into()),
            // A print-only member's own printers and data files stay on their device.
            "role" => {}
            "limit" => result.problems.push("The cloud holds as many labels as your plan allows. Upgrade, or take some out of the cloud to add more.".into()),
            "too_large" => result.problems.push(format!("“{}” is too large to sync.", o.id)),
            other => result.problems.push(format!("“{}” was not accepted ({other}).", o.id)),
        }
    }

    /// Fetches changes after `cursor` (of a workspace, or the person's own) into `result`;
    /// returns the new cursor.
    fn pull(&self, http: &dyn Http, scope: Option<&str>, extra: Value, mut cursor: u64, mine: &HashSet<u64>, result: &mut Exchange) -> Result<u64, String> {
        let path = if scope.is_some() { "workspace:pull" } else { "sync:pull" };
        loop {
            let mut args = extra.clone();
            args["token"] = json!(self.state.token);
            args["cursor"] = json!(cursor);
            args["limit"] = json!(50);
            let reply = self.call(http, "query", path, args)?;
            if scope.is_some_and(|s| reply["scope"] != s) {
                return Err(friendly("scope"));
            }
            // Our own uploads come back in the list; nothing to do for those.
            let docs: Vec<&Value> = reply["docs"].as_array().into_iter().flatten().filter(|d| !mine.contains(&uint(&d["rev"]).unwrap_or(0))).collect();
            let urls: Vec<&str> = docs.iter().filter_map(|d| d["url"].as_str()).collect();
            let mut files = http.get_all(&urls)?.into_iter();
            for d in docs {
                let rev = uint(&d["rev"]).unwrap_or(0);
                let payload = match (d["url"].as_str(), d["body"].as_str()) {
                    (Some(_), _) => files.next(),
                    (None, Some(body)) => Some(body.as_bytes().to_vec()),
                    _ => None,
                };
                let id = d["id"].as_str().unwrap_or("").to_string();
                if d["kind"] == TEMPLATE {
                    result.revs.push((id.clone(), rev));
                }
                result.incoming.push(Incoming {
                    kind: d["kind"].as_str().unwrap_or("").to_string(),
                    id,
                    updated: uint(&d["updated"]).unwrap_or(0),
                    deleted: d["deleted"].as_bool().unwrap_or(false),
                    keep: d["keep"].as_bool().unwrap_or(false),
                    payload,
                    gone: d["gone"].as_bool().unwrap_or(false),
                });
            }
            let next = uint(&reply["cursor"]).unwrap_or(cursor);
            if !reply["more"].as_bool().unwrap_or(false) {
                return Ok(next.max(cursor));
            }
            if next <= cursor {
                return Err("Sync stopped because the server repeated a page. Try again later.".into());
            }
            cursor = next;
        }
    }

    /// Step 3: stores what arrived and records what the cloud accepted.
    pub fn apply(&mut self, library: &mut Library, font: &LabelFont, exchange: Exchange) -> Report {
        if !self.signed_in() || exchange.session != self.session {
            return Report { problems: vec!["The signed-in account changed. Sync again.".into()], ..Default::default() };
        }
        if let Err(e) = library.check_current() {
            return Report { problems: vec![e], ..Default::default() };
        }
        if self.state.detach {
            let check_team = self.state.team && exchange.workspace.is_some();
            if let Err(error) = library.detach_personal(check_team) {
                return Report { problems: vec![error], ..Default::default() };
            }
            self.state.detach = false;
        }
        self.state.resend_labels = false;
        let mut report = Report {
            sent: exchange.sent,
            problems: exchange.problems,
            ..Default::default()
        };
        let mut changed = HashSet::new();
        for (id, revision) in exchange.accepted {
            // Only if the label was not edited again meanwhile.
            let current = library
                .entries()
                .iter()
                .find(|m| m.id == id)
                .map(|m| m.revision);
            if revision == 0 || current == Some(revision) {
                let _ = library.mark_synced(&id, revision);
            }
        }
        let mut failed_labels = HashSet::new();
        let mut retry_download = false;
        for d in exchange.incoming {
            if !d.deleted && !d.gone && d.payload.is_none() {
                retry_download = true;
                if d.kind == TEMPLATE { failed_labels.insert(d.id); }
                report.problems.push("An item was incomplete. Sync will retry.".into());
                continue;
            }
            if d.kind == TEMPLATE {
                let local = library.entries().iter().find(|m| m.id == d.id).cloned();
                let edited_here = local
                    .as_ref()
                    .is_some_and(|m| m.synced != m.revision && (m.cloud || m.deleted));
                // Deleted elsewhere but changed here: the change wins and is uploaded again.
                if edited_here && d.deleted && !d.gone {
                    continue;
                }
                // Already the same here (a full fetch brings everything).
                if !d.deleted && local.as_ref().is_some_and(|m| !m.deleted && m.cloud && m.synced == m.revision && Library::stamp_of(m) == d.updated) {
                    continue;
                }
                // Changed both here and elsewhere since the last sync: nothing is overwritten.
                // This device's version becomes a copy, and the label takes the other one.
                if edited_here && !d.gone && local.as_ref().is_some_and(|m| !m.deleted) {
                    match library.duplicate(&d.id, font) {
                        Ok(copy) => {
                            let name = local
                                .as_ref()
                                .map_or("Label".to_string(), |m| m.name.clone());
                            let tag = local.as_ref().map_or(String::new(), |m| m.tag.clone());
                            let _ =
                                library.rename(&copy, &format!("{name} (conflicted copy)"), &tag);
                            let _ = library.set_cloud(&copy, true);
                            report.problems.push(format!("“{name}” was changed on another device too. Your version is kept as “{name} (conflicted copy)”."));
                        }
                        Err(e) => {
                            retry_download = true;
                            failed_labels.insert(d.id.clone());
                            report.problems.push(format!("“{}” changed on two devices and could not be copied ({e}); kept this device's version.", d.id));
                            continue;
                        }
                    }
                }
                let done = if d.deleted {
                    library.apply_remote_delete(&d.id, d.updated, d.keep)
                } else if let Some(bytes) = &d.payload {
                    library.apply_remote(&d.id, bytes, d.updated, font)
                } else {
                    continue;
                };
                match done {
                    Ok(()) => {
                        report.received += 1;
                        if !d.deleted {
                            report.updated_labels.push(d.id.clone());
                        }
                        changed.insert(TEMPLATE.to_string());
                    }
                    Err(e) => {
                        retry_download = true;
                        failed_labels.insert(d.id);
                        report.problems.push(e);
                    }
                }
                continue;
            }
            let key = format!("{}/{}", d.kind, d.id);
            let here = self.state.entries.get(&key);
            if here.is_some_and(|e| !d.gone && e.updated >= d.updated && (e.dirty || e.updated == d.updated && e.deleted == d.deleted)) {
                continue;
            }
            if d.deleted && here.is_none_or(|e| e.deleted) {
                continue;
            }
            if d.deleted && d.kind == PRINTER {
                report.removed_printers.extend(self.get(PRINTER, &d.id));
            }
            let path = self.path(&d.kind, &d.id);
            let stored = match (&d.payload, d.deleted) {
                (Some(bytes), false) => path
                    .parent()
                    .map_or(Ok(()), |p| {
                        std::fs::create_dir_all(p).map_err(|e| e.to_string())
                    })
                    .and_then(|_| crate::formats::write_atomic(&path, bytes)),
                _ => {
                    let _ = std::fs::remove_file(&path);
                    Ok(())
                }
            };
            match stored {
                Ok(()) if d.gone => {
                    self.state.entries.remove(&key);
                    report.received += 1;
                    changed.insert(d.kind);
                }
                Ok(()) => {
                    self.state.entries.insert(
                        key,
                        Entry {
                            updated: d.updated,
                            deleted: d.deleted || d.payload.is_none(),
                            dirty: false,
                        },
                    );
                    report.received += 1;
                    changed.insert(d.kind);
                }
                Err(e) => {
                    retry_download = true;
                    report.problems.push(e);
                }
            }
        }
        // Do not use a revision we could not open as the base for a later edit.
        for (id, rev) in exchange.revs {
            if !failed_labels.contains(&id) {
                let seen = self.state.revs.entry(id).or_insert(0);
                *seen = (*seen).max(rev);
            }
        }
        if let Some(w) = exchange.workspace {
            if let Some(all) = &w.all {
                for kind in self.drop_missing(library, all, &mut report) {
                    changed.insert(kind);
                }
            }
            report.team_changed = self.state.scope != w.scope || self.state.team != w.team;
            self.state.scope = w.scope;
            if !retry_download {
                self.state.team_cursor = w.cursor;
            } else if report.team_changed {
                self.state.team_cursor = 0;
            }
            self.state.team = w.team;
            self.state.scope_server = self.url.clone();
        }
        library.share_new = self.shares_new();
        if !retry_download {
            self.state.cursor = exchange.cursor;
            self.state.last_sync = now_ms();
        }
        if let Err(e) = self.save() {
            report.problems.push(e);
        }
        report.changed = changed.into_iter().collect();
        report.changed.sort();
        report
    }

    /// The account works in another team or role now: what came from the workspace before and
    /// is not in `all` goes from this device. A label edited here and never sent stays, as
    /// this device's own. Returns the kinds that changed.
    fn drop_missing(&mut self, library: &mut Library, all: &HashSet<String>, report: &mut Report) -> Vec<String> {
        let mut changed = Vec::new();
        let labels: Vec<_> = library
            .entries()
            .iter()
            .filter(|m| m.cloud && m.synced != 0 && !all.contains(&format!("{TEMPLATE}/{}", m.id)))
            .map(|m| (m.id.clone(), m.deleted, m.synced == m.revision, Library::stamp_of(m)))
            .collect();
        for (id, deleted, same, stamp) in labels {
            let done = if deleted || !same {
                let kept = if deleted { Ok(()) } else { library.set_cloud(&id, false) };
                kept.and_then(|_| library.mark_synced(&id, 0))
            } else {
                library.apply_remote_delete(&id, stamp, false)
            };
            match done {
                Ok(()) => changed.push(TEMPLATE.to_string()),
                Err(e) => report.problems.push(e),
            }
        }
        let gone: Vec<String> = self
            .state
            .entries
            .iter()
            .filter(|(key, e)| !e.deleted && !e.dirty && in_workspace(key.split('/').next().unwrap_or("")) && !all.contains(*key))
            .map(|(key, _)| key.clone())
            .collect();
        for key in gone {
            let Some((kind, id)) = key.split_once('/') else { continue };
            if kind == PRINTER {
                report.removed_printers.extend(self.get(kind, id));
            }
            let _ = std::fs::remove_file(self.path(kind, id));
            self.state.entries.remove(&key);
            changed.push(kind.to_string());
        }
        changed
    }

    /// Whether new labels are kept in the cloud from the start: on every device of a person
    /// whose plan syncs, and with everyone in a team. As known now (for an app's start;
    /// `apply` keeps it up to date).
    pub fn shares_new(&self) -> bool {
        let plan = self.plan();
        self.signed_in() && !self.state.keep_new_here && if self.state.team { plan.shared_library } else { plan.sync }
    }

    /// Whether new labels stay on this device, by the person's choice.
    pub fn keeps_new_here(&self) -> bool {
        self.state.keep_new_here
    }

    pub fn keep_new_here(&mut self, on: bool) -> Result<(), String> {
        self.state.keep_new_here = on;
        self.save()
    }

    /// The three steps in one call, for callers that own the library outright.
    pub fn sync(
        &mut self,
        http: &dyn Http,
        library: &mut Library,
        font: &LabelFont,
    ) -> Result<Report, String> {
        library.check_current()?;
        let outgoing = self.outgoing(library);
        let exchange = self.exchange(http, outgoing)?;
        Ok(self.apply(library, font, exchange))
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

/// [`Http`] over ureq, for the desktop app and tests against the live service.
#[cfg(feature = "desktop")]
pub struct UreqHttp;

#[cfg(feature = "desktop")]
impl UreqHttp {
    /// HTTPS through the system's own TLS and certificate store. One client for each time
    /// limit, kept while the app runs: its connections stay open between requests, so the
    /// next check costs one short exchange instead of a new secure connection.
    pub(crate) fn agent(seconds: u64) -> ureq::Agent {
        static KEPT: std::sync::Mutex<Vec<(u64, ureq::Agent)>> = std::sync::Mutex::new(Vec::new());
        let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, agent)) = kept.iter().find(|(s, _)| *s == seconds) {
            return agent.clone();
        }
        let agent = Self::new_agent(seconds);
        kept.push((seconds, agent.clone()));
        agent
    }

    fn new_agent(seconds: u64) -> ureq::Agent {
        let tls = ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::NativeTls)
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .build();
        ureq::Agent::config_builder()
            .tls_config(tls)
            // Error replies carry a JSON body with the reason.
            .http_status_as_error(false)
            .timeout_global(Some(std::time::Duration::from_secs(seconds)))
            // Longer than the pause between two checks, shorter than servers wait.
            .max_idle_age(std::time::Duration::from_secs(50))
            .max_idle_connections_per_host(4)
            .build()
            .into()
    }
}

/// Why a request did not get through, in words that say what to do.
#[cfg(feature = "desktop")]
fn unreachable_server(e: ureq::Error) -> String {
    match e {
        ureq::Error::Timeout(_) => "The server did not answer in time. Try again in a moment".into(),
        ureq::Error::HostNotFound => "The server was not found. Check the internet connection".into(),
        ureq::Error::Io(_) | ureq::Error::ConnectionFailed => "The connection was interrupted. Check the internet connection".into(),
        other => other.to_string(),
    }
}

#[cfg(feature = "desktop")]
impl Http for UreqHttp {
    /// Four at a time, each on a kept connection: as many requests, in a fraction of the time.
    fn get_all(&self, urls: &[&str]) -> Result<Vec<Vec<u8>>, String> {
        const AT_ONCE: usize = 4;
        let mut files = Vec::with_capacity(urls.len());
        for some in urls.chunks(AT_ONCE) {
            let got: Vec<Result<Vec<u8>, String>> = std::thread::scope(|scope| {
                let asked: Vec<_> = some.iter().map(|url| scope.spawn(move || UreqHttp.get(url))).collect();
                asked.into_iter().map(|a| a.join().unwrap_or_else(|_| Err("A download failed".into()))).collect()
            });
            for file in got {
                files.push(file?);
            }
        }
        Ok(files)
    }

    fn post(&self, url: &str, content_type: &str, body: &[u8]) -> Result<Vec<u8>, String> {
        let mut reply = Self::agent(60)
            .post(url)
            .header("Content-Type", content_type)
            .send(body)
            .map_err(unreachable_server)?;
        reply
            .body_mut()
            .with_config()
            .limit(64 * 1024 * 1024)
            .read_to_vec()
            .map_err(unreachable_server)
    }

    fn get(&self, url: &str) -> Result<Vec<u8>, String> {
        let mut reply = Self::agent(120)
            .get(url)
            .call()
            .map_err(unreachable_server)?;
        if !reply.status().is_success() {
            return Err(format!("Download failed ({})", reply.status()));
        }
        reply
            .body_mut()
            .with_config()
            .limit(64 * 1024 * 1024)
            .read_to_vec()
            .map_err(unreachable_server)
    }
}

#[cfg(test)]
mod tests {
    /// One request on a new connection each time, and on the kept one:
    /// `LL_MEASURE_URL=<server> cargo test --release --lib connection_times -- --ignored --nocapture`.
    #[cfg(feature = "desktop")]
    #[test]
    #[ignore = "a measurement, not a check"]
    fn connection_times() {
        let url = format!("{}/api/query", std::env::var("LL_MEASURE_URL").unwrap());
        let body = br#"{"path":"sync:pull","args":{"token":"none","cursor":0},"format":"json"}"#;
        let ask = |agent: &ureq::Agent| {
            let t = std::time::Instant::now();
            agent.post(&url).header("Content-Type", "application/json").send(&body[..]).unwrap().body_mut().read_to_vec().unwrap();
            t.elapsed()
        };
        let middle = |mut times: Vec<std::time::Duration>| {
            times.sort();
            times[times.len() / 2]
        };
        let new = middle((0..15).map(|_| ask(&UreqHttp::new_agent(60))).collect());
        ask(&UreqHttp::agent(60));
        let kept = middle((0..15).map(|_| ask(&UreqHttp::agent(60))).collect());
        println!("a request takes {new:?} on a new connection, {kept:?} on the kept one");
    }

    #[test]
    fn a_server_fault_never_repeats_what_was_sent() {
        let raw = "[Request ID: 6102bc50fc5f0bf0] Server Error\nArgumentValidationError: Object contains extra field `name` that is not in the validator.\n\nObject: {email: \"a@example.com\", password: \"throwaway-pass-1\"}";
        let shown = fault(raw);
        assert!(shown.contains("older than the app") && !shown.contains("throwaway") && !shown.contains("example.com"), "{shown}");
        let shown = fault("[Request ID: 6102bc50fc5f0bf0] Server Error\nUncaught Error: password \"x1\"");
        assert!(shown.contains("6102bc50fc5f0bf0") && !shown.contains("x1"), "{shown}");
        assert_eq!(fault("Could not find public function for 'x'. Sent: password x1"), NOT_THERE_YET);
        assert!(!fault("").is_empty());
        assert_eq!(friendly("That printer is no longer offered by the other device."), "That printer is no longer offered by the other device.");
        assert!(friendly("odd_code").contains("odd_code"));
        assert_eq!(friendly("PC OFFICE already has 5 prints waiting."), "PC OFFICE already has 5 prints waiting.");
        assert!(!friendly("Bad request for secret already has foo prints waiting.").contains("secret"));
        assert!(!friendly(" already has 5 prints waiting.").contains("5"));
        assert!(!friendly("Your password hunter2 is wrong").contains("hunter2"));
        assert!(!friendly("Bad input: {password: \"x1\"}").contains("x1"));
    }

    /// New labels go to the person's other devices by themselves, unless the plan does not
    /// sync or the person keeps them here.
    #[test]
    fn new_labels_sync_from_the_start_when_the_plan_does() {
        let dir = std::env::temp_dir().join(format!("ll-new-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut cloud = Cloud::open(dir.clone());
        assert!(!cloud.shares_new(), "nobody is signed in");
        cloud.state.token = "t".repeat(64);
        cloud.state.email = "one@example.test".into();
        let plan = |cloud: &Cloud, sync: bool, shared: bool| {
            let status = json!({ "email": "one@example.test", "plan": { "id": "solo", "name": "Solo" }, "features": { "sync": sync, "sharedLibrary": shared }, "checked": now_ms() });
            std::fs::write(dir.join("plan.json"), status.to_string()).unwrap();
            cloud.shares_new()
        };
        assert!(plan(&cloud, true, false) && !plan(&cloud, false, false));
        cloud.state.team = true;
        assert!(plan(&cloud, true, true) && !plan(&cloud, true, false));
        cloud.keep_new_here(true).unwrap();
        assert!(!plan(&cloud, true, true));
        assert!(Cloud::open(dir.clone()).keeps_new_here(), "remembered");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_device_on_a_server_that_moved_here_comes_back_signed_in() {
        let dir = std::env::temp_dir().join(format!("ll-moved-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut cloud = Cloud::open(dir.clone());
        cloud.state.token = "t".repeat(64);
        cloud.state.server = "https://old.example.test".into();
        cloud.come_back_from("https://other.example.test/");
        assert_eq!(cloud.state.server, "https://old.example.test", "another chosen server stays");
        cloud.come_back_from("https://old.example.test/");
        assert!(!cloud.custom_server());
        assert!(cloud.signed_in(), "the session moved with the account");
        let reopened: State = serde_json::from_slice(&std::fs::read(dir.join("sync.json")).unwrap()).unwrap();
        assert_eq!(reopened.server, "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    use super::*;
    use crate::model::Project;
    use std::cell::RefCell;

    /// An in-memory stand-in for the service with the same rules (newest wins,
    /// revisions per account, tombstones).
    #[derive(Default)]
    struct Fake {
        docs: RefCell<Vec<Value>>,
        files: RefCell<Vec<Vec<u8>>>,
        rev: RefCell<u64>,
        /// The workspace's scope; None is a server from before workspaces.
        scope: RefCell<Option<String>>,
        /// Labels this account may not see.
        hidden: RefCell<Vec<String>>,
    }
    impl Http for Fake {
        fn post(&self, url: &str, _ct: &str, body: &[u8]) -> Result<Vec<u8>, String> {
            if url.starts_with("upload:") {
                self.files.borrow_mut().push(body.to_vec());
                return Ok(
                    json!({ "storageId": format!("f{}", self.files.borrow().len() - 1) })
                        .to_string()
                        .into_bytes(),
                );
            }
            let req: Value = serde_json::from_slice(body).unwrap();
            let args = &req["args"];
            let scope = self.scope.borrow().clone();
            let value = match req["path"].as_str().unwrap() {
                "workspace:open" if scope.is_none() => {
                    return Ok(json!({ "status": "error", "errorMessage": "Could not find public function for 'workspace:open'." }).to_string().into_bytes());
                }
                "workspace:open" => json!({ "scope": scope, "team": true, "more": false }),
                "workspace:push" if args["scope"] != json!(scope) => {
                    return Ok(json!({ "status": "error", "errorData": "scope" }).to_string().into_bytes());
                }
                "auth:signIn" | "auth:signUp" => json!({ "token": "tok", "email": args["email"] }),
                "accounts:signOut" => Value::Null,
                "sync:uploadUrl" => json!("upload:1"),
                "sync:push" | "workspace:push" => {
                    let mut results = Vec::new();
                    for c in args["docs"].as_array().unwrap() {
                        if self.hidden.borrow().iter().any(|h| c["id"] == h.as_str()) {
                            results.push(json!({ "status": "hidden", "rev": 0 }));
                            continue;
                        }
                        let mut docs = self.docs.borrow_mut();
                        let at = docs
                            .iter()
                            .position(|d| d["kind"] == c["kind"] && d["id"] == c["id"]);
                        if at.is_some_and(|i| uint(&docs[i]["updated"]) > uint(&c["updated"])) {
                            results.push(json!({ "status": "stale", "rev": 0 }));
                            continue;
                        }
                        *self.rev.borrow_mut() += 1;
                        let mut doc = c.clone();
                        doc["rev"] = json!(*self.rev.borrow() as f64);
                        doc["updated"] = json!(uint(&c["updated"]).unwrap() as f64);
                        match at {
                            Some(i) => docs[i] = doc,
                            None => docs.push(doc),
                        }
                        results.push(json!({ "status": "ok", "rev": *self.rev.borrow() as f64 }));
                    }
                    json!({ "results": results })
                }
                "sync:pull" | "workspace:pull" => {
                    let own = args["own"] == true;
                    let cursor = uint(&args["cursor"]).unwrap();
                    let mut docs: Vec<Value> = self
                        .docs
                        .borrow()
                        .iter()
                        .filter(|d| uint(&d["rev"]).unwrap() > cursor)
                        .filter(|d| scope.is_none() || own != in_workspace(d["kind"].as_str().unwrap()))
                        .cloned()
                        .collect();
                    docs.sort_by_key(|d| uint(&d["rev"]));
                    for d in docs.iter_mut() {
                        if self.hidden.borrow().iter().any(|h| d["id"] == h.as_str()) {
                            d["deleted"] = json!(true);
                            d["gone"] = json!(true);
                        }
                        d["url"] = match d["storageId"].as_str() {
                            Some(f) if d["deleted"] == false => json!(format!("file:{}", &f[1..])),
                            _ => Value::Null,
                        };
                        if d.get("body").is_none() || d["deleted"] == true {
                            d["body"] = Value::Null;
                        }
                    }
                    let cursor = docs.last().map_or(cursor, |d| uint(&d["rev"]).unwrap());
                    json!({ "docs": docs, "cursor": cursor as f64, "more": false, "scope": scope })
                }
                other => panic!("unexpected call {other}"),
            };
            Ok(json!({ "status": "success", "value": value })
                .to_string()
                .into_bytes())
        }
        fn get(&self, url: &str) -> Result<Vec<u8>, String> {
            let i: usize = url.strip_prefix("file:").unwrap().parse().unwrap();
            Ok(self.files.borrow()[i].clone())
        }
    }

    struct Device {
        cloud: Cloud,
        library: Library,
    }
    fn device(name: &str) -> Device {
        let dir = std::env::temp_dir().join(format!("ls-sync-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut cloud = Cloud::open(dir.join("cloud"));
        cloud.url = "fake:".into();
        Device {
            cloud,
            library: Library::open(dir.join("Templates")).unwrap(),
        }
    }

    #[test]
    fn stale_or_damaged_library_blocks_sync_before_exchange() {
        let font = crate::render::load_font().unwrap();
        let net = Fake::default();
        let mut d = device("blocked");
        d.cloud.sign_in(&net, "a@example.com", "password1", "A", true).unwrap();
        let dir = d.library.dir().to_owned();
        std::fs::write(dir.join("index.json"), b"broken").unwrap();
        let before = std::fs::read(d.cloud.dir().join("sync.json")).unwrap();
        for _ in 0..2 {
            assert!(d.cloud.sync(&net, &mut d.library, &font).is_err());
            assert_eq!(std::fs::read(d.cloud.dir().join("sync.json")).unwrap(), before);
            d.library = Library::open(dir.clone()).unwrap();
        }
    }

    #[test]
    fn switching_accounts_keeps_old_uploads_off_the_new_account() {
        let font = crate::render::load_font().unwrap();
        let net = Fake::default();
        let mut d = device("switch");
        d.cloud.sign_in(&net, "a@example.com", "password1", "A", true).unwrap();
        let id = d.library.store(&Project::default(), None, None, &font).unwrap();
        d.library.set_cloud(&id, true).unwrap();
        d.cloud.put(PRINTER, "counter", &json!({"name":"Counter"})).unwrap();
        assert_eq!(d.cloud.sync(&net, &mut d.library, &font).unwrap().sent, 2);
        d.cloud.put(HISTORY, "personal", &json!({"name":"Order"})).unwrap();
        let stale = d.cloud.outgoing(&d.library);
        d.cloud.sign_out(&net).unwrap();
        let mut reopened = Cloud::open(d.cloud.dir.clone());
        reopened.url = "fake:".into();
        reopened.adopt_session(&"b".repeat(64), "b@example.com").unwrap();
        let other = Fake::default();
        assert!(reopened.outgoing(&d.library).is_empty());
        assert!(reopened.exchange(&other, stale).is_err());
        assert_eq!(reopened.sync(&other, &mut d.library, &font).unwrap().sent, 0);
        assert!(!d.library.get(&id).unwrap().cloud);
        reopened.sign_out(&other).unwrap();
        reopened.sign_in(&other, "B@example.com", "password1", "B", false).unwrap();
        assert_eq!(reopened.sync(&other, &mut d.library, &font).unwrap().sent, 0);
        assert!(other.docs.borrow().is_empty());
        d.library.set_cloud(&id, true).unwrap();
        assert_eq!(reopened.sync(&other, &mut d.library, &font).unwrap().sent, 1);
    }

    #[test]
    fn saving_one_label_sends_only_that_revision_and_receivers_pull_deltas() {
        let font = crate::render::load_font().unwrap();
        let net = Fake::default();
        *net.scope.borrow_mut() = Some("team:owner".into());
        let (mut a, mut b) = (device("save-a"), device("save-b"));
        for device in [&mut a, &mut b] {
            device.cloud.sign_in(&net, "x@example.com", "password1", "test", false).unwrap();
            device.cloud.sync(&net, &mut device.library, &font).unwrap();
        }
        let mut label = Project::default();
        let id = a.library.store(&label, None, None, &font).unwrap();
        let other = a.library.store(&label, None, None, &font).unwrap();
        a.library.set_cloud(&id, true).unwrap();
        a.library.set_cloud(&other, true).unwrap();
        a.cloud.put(PRINTER, "later", &json!({"name": "Later"})).unwrap();
        let pending = a.cloud.saved_label(&a.library, &id);
        assert_eq!(pending.len(), 1);
        let first = a.cloud.exchange(&net, pending).unwrap();
        label.name = "Edited while sending".into();
        a.library.store(&label, Some(&id), None, &font).unwrap();
        assert_eq!(a.cloud.apply(&mut a.library, &font, first).sent, 1);
        let latest = a.cloud.saved_label(&a.library, &id);
        assert_eq!(latest.len(), 1);
        let next = a.cloud.exchange(&net, latest).unwrap();
        a.cloud.apply(&mut a.library, &font, next);
        assert_eq!(a.cloud.outgoing(&a.library).len(), 2);
        assert_eq!(net.docs.borrow().len(), 1);
        // A missing or corrupt response must leave both the cursor and base
        // revision untouched so that a subsequent receive retries this label.
        for payload in [None, Some(b"{".to_vec())] {
            let mut broken = b.cloud.receive_changes(&net).unwrap().unwrap();
            broken.incoming[0].payload = payload;
            let previous = b.cloud.last_sync();
            let failed = b.cloud.apply(&mut b.library, &font, broken);
            assert_eq!(failed.problems.len(), 1);
            assert!(failed.updated_labels.is_empty());
            assert!(!b.cloud.state.revs.contains_key(&id));
            assert_eq!(b.cloud.last_sync(), previous);
        }
        let delta = b.cloud.receive_changes(&net).unwrap().unwrap();
        let r = b.cloud.apply(&mut b.library, &font, delta);
        assert_eq!(r.updated_labels, [id.clone()]);
        assert_eq!(b.library.load(&id).unwrap().name, "Edited while sending");
        assert!(b.cloud.receive_changes(&net).unwrap().is_none());
        assert!(b.library.get(&other).is_none());
        a.library.set_cloud(&id, false).unwrap();
        assert!(a.cloud.saved_label(&a.library, &id).is_empty());
    }

    #[test]
    fn two_devices_share_labels_documents_and_deletions() {
        let font = crate::render::load_font().unwrap();
        let net = Fake::default();
        let (mut a, mut b) = (device("a"), device("b"));
        a.cloud
            .sign_in(&net, "x@example.com", "password1", "A", true)
            .unwrap();
        b.cloud
            .sign_in(&net, "x@example.com", "password1", "B", false)
            .unwrap();
        assert_eq!(a.cloud.email(), Some("x@example.com"));

        // A label kept local stays local; one marked for the cloud reaches B.
        let mut p = Project::default();
        p.name = "Private".into();
        let private = a.library.store(&p, None, None, &font).unwrap();
        p.name = "Shared".into();
        let shared = a.library.store(&p, None, None, &font).unwrap();
        a.library.set_cloud(&shared, true).unwrap();
        a.cloud
            .put(PRINTER, "p1", &json!({ "name": "Office" }))
            .unwrap();
        let r = a.cloud.sync(&net, &mut a.library, &font).unwrap();
        assert_eq!((r.sent, r.received), (2, 0), "{r:?}");
        assert_eq!(
            a.cloud.sync(&net, &mut a.library, &font).unwrap().sent,
            0,
            "nothing left to send"
        );

        let r = b.cloud.sync(&net, &mut b.library, &font).unwrap();
        assert_eq!(r.received, 2);
        assert_eq!(r.changed, ["printer", "template"]);
        assert_eq!(b.library.list().len(), 1);
        assert_eq!(b.library.load(&shared).unwrap().name, "Shared");
        assert!(b.library.get(&private).is_none());
        assert!(b.library.thumbnail_path(&shared).exists());
        assert_eq!(b.cloud.get(PRINTER, "p1").unwrap()["name"], "Office");

        // B edits both; A receives the edits and sends nothing back.
        let mut edited = b.library.load(&shared).unwrap();
        edited.name = "Shared v2".into();
        b.library
            .store(&edited, Some(&shared), None, &font)
            .unwrap();
        b.cloud
            .put(PRINTER, "p1", &json!({ "name": "Warehouse" }))
            .unwrap();
        assert_eq!(b.cloud.sync(&net, &mut b.library, &font).unwrap().sent, 2);
        let r = a.cloud.sync(&net, &mut a.library, &font).unwrap();
        assert_eq!((r.sent, r.received), (0, 2), "{r:?}");
        assert_eq!(a.library.get(&shared).unwrap().name, "Shared v2");
        assert_eq!(a.cloud.list(PRINTER)[0].1["name"], "Warehouse");

        // Taking a label out of the cloud leaves the other device's copy in place.
        a.library.set_cloud(&shared, false).unwrap();
        a.cloud.sync(&net, &mut a.library, &font).unwrap();
        b.cloud.sync(&net, &mut b.library, &font).unwrap();
        assert!(b.library.get(&shared).is_some_and(|m| !m.cloud));
        assert_eq!(b.cloud.sync(&net, &mut b.library, &font).unwrap().sent, 0);

        // Deleting a cloud label and a document removes them everywhere.
        b.library.set_cloud(&shared, true).unwrap();
        b.cloud.sync(&net, &mut b.library, &font).unwrap();
        a.cloud.sync(&net, &mut a.library, &font).unwrap();
        assert!(a.library.get(&shared).unwrap().cloud);
        a.library.delete(&shared).unwrap();
        a.cloud.remove(PRINTER, "p1").unwrap();
        assert_eq!(a.cloud.sync(&net, &mut a.library, &font).unwrap().sent, 2);
        b.cloud.sync(&net, &mut b.library, &font).unwrap();
        assert!(b.library.get(&shared).is_none());
        assert!(b.cloud.list(PRINTER).is_empty());
        assert_eq!(a.library.list().len(), 1, "the private label is untouched");
    }

    /// The server gets workspaces, an admin restricts a label, then the person leaves the team.
    #[test]
    fn a_team_workspace_shares_hides_and_leaves() {
        let http = Fake::default();
        let font = crate::render::load_font().unwrap();
        let mut a = device("team-a");
        let mut b = device("team-b");
        let mut p = Project::default();
        let mut label = |d: &mut Device, name: &str| {
            p.name = name.into();
            d.library.store(&p, None, None, &font).unwrap()
        };
        for d in [&mut a, &mut b] {
            d.cloud.sign_in(&http, "a@b.c", "password", "x", false).unwrap();
        }
        let (shelf, secret, edited) = (label(&mut a, "Shelf"), label(&mut a, "Secret"), label(&mut a, "Edited"));
        for id in [&shelf, &secret, &edited] {
            a.library.set_cloud(id, true).unwrap();
        }
        a.cloud.put(PRINTER, "pr1", &json!({ "name": "Counter", "address": "10.0.0.9" })).unwrap();
        a.cloud.put(HISTORY, "h1", &json!({ "name": "Shelf" })).unwrap();
        a.cloud.sync(&http, &mut a.library, &font).unwrap();
        b.cloud.sync(&http, &mut b.library, &font).unwrap();
        assert_eq!(b.library.list().len(), 3);

        // The server is updated: the same things, nothing lost or copied.
        *http.scope.borrow_mut() = Some("team:editor".into());
        for d in [&mut a, &mut b] {
            let r = d.cloud.sync(&http, &mut d.library, &font).unwrap();
            assert_eq!((r.received, r.problems.len(), d.library.list().len()), (0, 0, 3));
        }
        b.cloud.state.entries.clear();

        // Restricted: gone even where it was edited meanwhile.
        http.hidden.borrow_mut().push(secret.clone());
        let mut changed = b.library.load(&secret).unwrap();
        changed.name = "Secret 2".into();
        b.library.store(&changed, Some(&secret), None, &font).unwrap();
        b.cloud.sync(&http, &mut b.library, &font).unwrap();
        assert!(b.library.get(&secret).is_none());
        assert_eq!(b.library.list().len(), 2, "no copy of a restricted label");

        // Out of the team: its items go; a label edited here and not sent stays, unshared.
        let mut mine = a.library.load(&edited).unwrap();
        mine.name = "Edited here".into();
        a.library.store(&mine, Some(&edited), None, &font).unwrap();
        http.docs.borrow_mut().retain(|d| d["kind"] == HISTORY);
        *http.scope.borrow_mut() = Some("home:owner".into());
        let r = a.cloud.sync(&http, &mut a.library, &font).unwrap();
        assert_eq!(r.removed_printers, [json!({ "name": "Counter", "address": "10.0.0.9" })]);
        assert!(a.cloud.get(PRINTER, "pr1").is_none());
        assert!(a.cloud.get(HISTORY, "h1").is_some(), "print history is the person's own");
        let left = a.library.list();
        assert_eq!(left.iter().map(|m| (m.name.as_str(), m.cloud)).collect::<Vec<_>>(), [("Edited here", false)]);
        a.cloud.sync(&http, &mut a.library, &font).unwrap();
        assert!(http.docs.borrow().iter().all(|d| d["kind"] == HISTORY), "nothing of the old team reaches the new one");

        // What was deleted or restricted here for one person is not deleted for the next one
        // who signs in on this device.
        let mut c = device("team-c");
        *http.scope.borrow_mut() = Some("team:editor".into());
        c.cloud.put(PRINTER, "pr2", &json!({ "name": "Back room" })).unwrap();
        c.cloud.sign_in(&http, "c@b.c", "password", "x", false).unwrap();
        c.cloud.sync(&http, &mut c.library, &font).unwrap();
        http.hidden.borrow_mut().push("pr2".into());
        *http.rev.borrow_mut() += 1;
        let rev = *http.rev.borrow();
        http.docs.borrow_mut().iter_mut().find(|d| d["id"] == "pr2").unwrap()["rev"] = json!(rev);
        c.cloud.sync(&http, &mut c.library, &font).unwrap();
        assert!(c.cloud.get(PRINTER, "pr2").is_none());
        *http.scope.borrow_mut() = Some("home:owner".into());
        c.cloud.state.team = false;
        c.cloud.sign_out(&http).unwrap();
        http.hidden.borrow_mut().clear();
        *http.scope.borrow_mut() = Some("team:admin".into());
        c.cloud.sign_in(&http, "admin@b.c", "password", "x", false).unwrap();
        c.cloud.sync(&http, &mut c.library, &font).unwrap();
        assert!(http.docs.borrow().iter().any(|d| d["id"] == "pr2" && d["deleted"] == false));
        assert!(c.cloud.get(PRINTER, "pr2").is_some());
        http.docs.borrow_mut().retain(|d| d["kind"] == HISTORY);

        // Signing in as someone else on the same server does not hand over the team's items.
        b.cloud.sign_out(&http).unwrap();
        b.cloud.sign_in(&http, "other@b.c", "password", "x", false).unwrap();
        b.cloud.sync(&http, &mut b.library, &font).unwrap();
        assert!(b.library.list().is_empty());
        assert!(http.docs.borrow().iter().all(|d| d["kind"] == HISTORY));
    }

    #[test]
    fn the_newest_change_wins_a_conflict() {
        let font = crate::render::load_font().unwrap();
        let net = Fake::default();
        let (mut a, mut b) = (device("ca"), device("cb"));
        a.cloud
            .sign_in(&net, "x@example.com", "password1", "A", true)
            .unwrap();
        b.cloud
            .sign_in(&net, "x@example.com", "password1", "B", false)
            .unwrap();
        a.cloud
            .put(SETTINGS, "app", &json!({ "theme": "light" }))
            .unwrap();
        a.cloud.sync(&net, &mut a.library, &font).unwrap();
        b.cloud.sync(&net, &mut b.library, &font).unwrap();
        // Both change it offline; B's change is the later one.
        a.cloud
            .put(SETTINGS, "app", &json!({ "theme": "dark" }))
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        b.cloud
            .put(SETTINGS, "app", &json!({ "theme": "system" }))
            .unwrap();
        b.cloud.sync(&net, &mut b.library, &font).unwrap();
        a.cloud.sync(&net, &mut a.library, &font).unwrap();
        assert_eq!(a.cloud.get(SETTINGS, "app").unwrap()["theme"], "system");
        b.cloud.sync(&net, &mut b.library, &font).unwrap();
        assert_eq!(b.cloud.get(SETTINGS, "app").unwrap()["theme"], "system");
        // Signed out, nothing syncs, and the documents stay.
        a.cloud.forget().unwrap();
        assert!(a.cloud.sync(&net, &mut a.library, &font).is_err());
        assert!(a.cloud.get(SETTINGS, "app").is_some());
    }

    /// Against the real service, as the desktop app talks to it:
    /// `SYNC_TEST_EMAIL=… SYNC_TEST_PASSWORD=… cargo test --lib sync::tests::live -- --ignored --nocapture`
    #[cfg(feature = "desktop")]
    #[test]
    #[ignore]
    fn live() {
        let font = crate::render::load_font().unwrap();
        let (email, password) = (
            std::env::var("SYNC_TEST_EMAIL").unwrap(),
            std::env::var("SYNC_TEST_PASSWORD").unwrap(),
        );
        let mut pc = device("live");
        pc.cloud.url = service_url();
        pc.cloud
            .sign_in(&UreqHttp, &email, &password, "Desktop test", false)
            .unwrap();
        let report = pc.cloud.sync(&UreqHttp, &mut pc.library, &font).unwrap();
        println!("{report:?}");
        for m in pc.library.list() {
            println!(
                "label: {} {}x{} cloud={}",
                m.name, m.width, m.height, m.cloud
            );
        }
        for kind in [PRINTER, HISTORY, DATA, SETTINGS] {
            println!("{kind}: {}", pc.cloud.list(kind).len());
        }
        // A label made here goes up for the phone to fetch.
        if std::env::var("SYNC_TEST_PUSH").is_ok() {
            let mut p = Project::default();
            p.name = "From the PC".into();
            let id = pc.library.store(&p, None, None, &font).unwrap();
            pc.library.set_cloud(&id, true).unwrap();
            println!(
                "{:?}",
                pc.cloud.sync(&UreqHttp, &mut pc.library, &font).unwrap()
            );
        }
        pc.cloud.sign_out(&UreqHttp).unwrap();
    }

    /// Against a DEV deployment: a new account's trial, the printer meter, and a label
    /// changed on two devices at once kept as a conflicted copy.
    /// `LABEL_STUDIO_SYNC_URL=http://127.0.0.1:3210 cargo test --lib sync::tests::live_plans -- --ignored`
    /// against a throwaway server only (it makes accounts): a local community server.
    #[cfg(feature = "desktop")]
    #[test]
    #[ignore]
    fn live_plans() {
        use account::PrintCheck;
        let url = service_url();
        assert!(
            url.starts_with("http://127.0.0.1") || url.starts_with("http://localhost"),
            "a local throwaway server only, not {url}"
        );
        let font = crate::render::load_font().unwrap();
        let email = format!("conflict-{}@example.com", now_ms());
        let (mut a, mut b) = (device("live-a"), device("live-b"));
        a.cloud.url = url.clone();
        b.cloud.url = url;
        a.cloud
            .sign_in(&UreqHttp, &email, "correct horse battery", "PC", true)
            .unwrap();
        b.cloud
            .sign_in(&UreqHttp, &email, "correct horse battery", "Phone", false)
            .unwrap();
        let plan = a.cloud.refresh_plan(&UreqHttp).unwrap();
        assert_eq!(
            (plan.id.as_str(), plan.source.as_str(), plan.trial_days_left),
            ("business", "trial", 14)
        );
        b.cloud.refresh_plan(&UreqHttp).unwrap();
        assert_eq!(a.cloud.plan().stations, Some(10));
        let key = account::printer_key("ble://AA:BB:CC:DD:EE:01");
        assert_eq!(
            a.cloud
                .check_print(&UreqHttp, &key, "LD0801", "bluetooth", "Test", 1, 1, None),
            PrintCheck::Allowed
        );

        // A label on both devices.
        let mut p = Project::default();
        p.name = "Shelf".into();
        let id = a.library.store(&p, None, None, &font).unwrap();
        a.library.set_cloud(&id, true).unwrap();
        a.cloud.sync(&UreqHttp, &mut a.library, &font).unwrap();
        b.cloud.sync(&UreqHttp, &mut b.library, &font).unwrap();
        assert!(b.library.get(&id).is_some());
        // Both change it before either syncs again.
        let mut pa = a.library.load(&id).unwrap();
        pa.width = 70.;
        a.library.store(&pa, Some(&id), None, &font).unwrap();
        let mut pb = b.library.load(&id).unwrap();
        pb.width = 90.;
        b.library.store(&pb, Some(&id), None, &font).unwrap();
        a.cloud.sync(&UreqHttp, &mut a.library, &font).unwrap();
        let report = b.cloud.sync(&UreqHttp, &mut b.library, &font).unwrap();
        println!("{report:?}");
        // B keeps A's version under the name and its own as a copy; nothing is lost.
        assert_eq!(b.library.load(&id).unwrap().width, 70.);
        let copy = b
            .library
            .list()
            .into_iter()
            .find(|m| m.name == "Shelf (conflicted copy)")
            .expect("conflicted copy");
        assert_eq!(b.library.load(&copy.id).unwrap().width, 90.);
        // The copy reaches A too.
        b.cloud.sync(&UreqHttp, &mut b.library, &font).unwrap();
        a.cloud.sync(&UreqHttp, &mut a.library, &font).unwrap();
        assert!(a
            .library
            .list()
            .iter()
            .any(|m| m.name == "Shelf (conflicted copy)"));
        a.cloud.delete_account(&UreqHttp).unwrap();
    }

    /// Convex's concurrency give-ups are retried; a lasting one becomes a plain message.
    #[test]
    fn busy_answers_are_retried() {
        struct Busy(std::cell::Cell<u32>, u32);
        impl Http for Busy {
            fn post(&self, _: &str, _: &str, _: &[u8]) -> Result<Vec<u8>, String> {
                self.0.set(self.0.get() + 1);
                Ok(if self.0.get() <= self.1 {
                    br#"{"code":"OptimisticConcurrencyControlFailure","message":"changed"}"#.to_vec()
                } else {
                    br#"{"status":"success","value":7}"#.to_vec()
                })
            }
            fn get(&self, _: &str) -> Result<Vec<u8>, String> {
                Err("no".into())
            }
        }
        let dir = std::env::temp_dir().join(format!("ls-busy-{}", std::process::id()));
        let mut cloud = Cloud::open(dir.clone());
        cloud.set_server("https://sync.example.test").unwrap();
        let twice = Busy(std::cell::Cell::new(0), 2);
        assert_eq!(cloud.call(&twice, "mutation", "x:y", json!({})).unwrap(), json!(7));
        assert_eq!(twice.0.get(), 3);
        let always = Busy(std::cell::Cell::new(0), 99);
        assert!(cloud.call(&always, "mutation", "x:y", json!({})).unwrap_err().contains("busy"));
        assert_eq!(always.0.get(), 4);
        let _ = std::fs::remove_dir_all(dir);
    }


    /// Moving from one server to another (a community server to LL Studio Cloud): sign out,
    /// choose the other server, sign up there, and everything on this device goes up.
    /// `LL_MOVE_FROM=http://127.0.0.1:3210 LL_MOVE_TO=http://127.0.0.1:8789 cargo test --lib moving_ -- --ignored`
    /// (throwaway local servers only: it makes accounts).
    #[cfg(feature = "desktop")]
    #[test]
    #[ignore]
    fn moving_between_servers_requires_explicit_sharing() {
        let (from, to) = (std::env::var("LL_MOVE_FROM").unwrap(), std::env::var("LL_MOVE_TO").unwrap());
        for u in [&from, &to] {
            assert!(u.starts_with("http://127.0.0.1"), "local throwaway servers only, not {u}");
        }
        let font = crate::render::load_font().unwrap();
        let mut d = device("move");
        d.cloud.set_server(&from).unwrap();
        let email = format!("mover-{}@example.com", now_ms());
        d.cloud.sign_in(&UreqHttp, &email, "correct horse battery", "PC", true).unwrap();
        d.cloud.put(PRINTER, "p1", &json!({ "name": "Shelf printer" })).unwrap();
        let mut p = Project::default();
        p.name = "Moving label".into();
        let id = d.library.store(&p, None, None, &font).unwrap();
        d.library.set_cloud(&id, true).unwrap();
        d.cloud.sync(&UreqHttp, &mut d.library, &font).unwrap();

        // The move: sign out, the other server, a new account there.
        d.cloud.sign_out(&UreqHttp).unwrap();
        d.cloud.set_server(&to).unwrap();
        d.cloud.sign_in(&UreqHttp, &email, "correct horse battery", "PC", true).unwrap();
        let report = d.cloud.sync(&UreqHttp, &mut d.library, &font).unwrap();
        assert_eq!(report.sent, 0, "{report:?}");
        d.library.set_cloud(&id, true).unwrap();
        assert_eq!(d.cloud.sync(&UreqHttp, &mut d.library, &font).unwrap().sent, 1);

        // A second device receives only the item intentionally shared.
        let mut other = device("move-phone");
        other.cloud.set_server(&to).unwrap();
        other.cloud.sign_in(&UreqHttp, &email, "correct horse battery", "Phone", false).unwrap();
        other.cloud.sync(&UreqHttp, &mut other.library, &font).unwrap();
        assert!(other.cloud.get(PRINTER, "p1").is_none());
        assert!(other.library.list().iter().any(|m| m.name == "Moving label"));
    }

}
