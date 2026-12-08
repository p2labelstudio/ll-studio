//! Anonymous usage data and the "how's it going?" feedback prompt, shared by the desktop app and
//! the phone apps.
//!
//! What is counted, and only with the person's say-so (`consent`): how often features are used
//! (prints, labels printed from data, barcodes added, imports), the kinds of printers (TSPL, ZPL,
//! Windows driver…), the platform, app version and edition. Never label contents, file names,
//! account details or anything typed. Once a day the counts go to the account server's
//! /telemetry route with a random install id (not tied to an account); the server adds the
//! country and city from the connection's IP address and keeps nothing else about it.
//!
//! The official editions start with sharing on (disclosed in the privacy policy, with a switch
//! in Settings); the community edition asks first and shares nothing until the person agrees.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// When to ask for feedback: after this many days of use and this many prints.
pub const FEEDBACK_AFTER_DAYS: u64 = 7;
pub const FEEDBACK_AFTER_PRINTS: u64 = 10;
/// "Later" asks again after this many days.
const FEEDBACK_LATER_DAYS: u64 = 30;
const DAY_MS: u64 = 86_400_000;

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct Telemetry {
    /// Random, made on this device; not linked to an account.
    pub install_id: String,
    /// None: not asked yet (the community edition asks); Some(true/false): the person's choice.
    pub consent: Option<bool>,
    /// First time the app ran (ms).
    pub first_seen: u64,
    /// Prints ever, for the feedback prompt (kept on the device).
    pub prints: u64,
    /// Feature counts since the last daily send.
    pub counts: BTreeMap<String, u64>,
    /// Printer kinds seen since the last send ("tspl", "zpl", "windows"…).
    pub printers: BTreeMap<String, u64>,
    /// The day (ms / DAY_MS) counts were last sent.
    pub sent_day: u64,
    /// Feedback: sent or "don't ask again", and when "later" was chosen.
    pub feedback_done: bool,
    pub feedback_later: u64,
    /// Where this record is kept (not saved in it).
    #[serde(skip)]
    path: Option<PathBuf>,
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn random_id() -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(now_ms().to_le_bytes());
    h.update(std::process::id().to_le_bytes());
    let here = 0u8;
    h.update((&here as *const u8 as usize).to_le_bytes());
    h.update(format!("{:?}", std::thread::current().id()).as_bytes());
    h.finalize()[..12].iter().map(|b| format!("{b:02x}")).collect()
}

fn file() -> PathBuf {
    crate::paths::local_data_or_temp().join("telemetry.json")
}

impl Telemetry {
    /// This device's record, made on first use.
    pub fn load() -> Self {
        Self::load_from(&file())
    }

    /// The record kept in `dir` (the phone apps keep it in their own folder).
    pub fn load_in(dir: &std::path::Path) -> Self {
        Self::load_from(&dir.join("telemetry.json"))
    }

    fn load_from(path: &std::path::Path) -> Self {
        let mut t: Telemetry = std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        if t.install_id.is_empty() {
            t.install_id = random_id();
            t.first_seen = now_ms();
        }
        t.path = Some(path.to_path_buf());
        t
    }

    pub fn save(&self) {
        self.save_to(&self.path.clone().unwrap_or_else(file));
    }

    fn save_to(&self, path: &std::path::Path) {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(bytes) = serde_json::to_vec(self) {
            let _ = std::fs::write(path, bytes);
        }
    }

    /// Whether usage data may be sent. `official`: the official editions share unless switched off.
    pub fn sharing(&self, official: bool) -> bool {
        self.consent.unwrap_or(official)
    }

    /// Counts one use of a feature (`print`, `print_records`, `barcode`, `import`…).
    pub fn count(&mut self, what: &str) {
        *self.counts.entry(what.to_string()).or_default() += 1;
        if what == "print" {
            self.prints += 1;
        }
    }

    pub fn printer(&mut self, kind: &str) {
        *self.printers.entry(kind.to_lowercase()).or_default() += 1;
    }

    /// The day's report, when one is due and sharing is on: the counts since the last send.
    pub fn due(&self, official: bool, edition: &str, platform: &str, version: &str) -> Option<Value> {
        let today = now_ms() / DAY_MS;
        if !self.sharing(official) || self.sent_day == today {
            return None;
        }
        Some(json!({
            "install": self.install_id,
            "edition": edition,
            "platform": platform,
            "version": version,
            "days": (now_ms().saturating_sub(self.first_seen)) / DAY_MS,
            "counts": self.counts,
            "printers": self.printers,
        }))
    }

    /// After the server took the report: counts start again.
    pub fn sent(&mut self) {
        self.sent_day = now_ms() / DAY_MS;
        self.counts.clear();
        self.printers.clear();
    }

    /// Whether to show the feedback card now.
    pub fn feedback_due(&self) -> bool {
        let now = now_ms();
        !self.feedback_done
            && now.saturating_sub(self.first_seen) >= FEEDBACK_AFTER_DAYS * DAY_MS
            && self.prints >= FEEDBACK_AFTER_PRINTS
            && now.saturating_sub(self.feedback_later) >= FEEDBACK_LATER_DAYS * DAY_MS
    }

    /// "Later": ask again in a month.
    pub fn feedback_later(&mut self) {
        self.feedback_later = now_ms();
    }

    /// Sent, or "don't ask again".
    pub fn feedback_finished(&mut self) {
        self.feedback_done = true;
    }
}

/// Sends the day's report to the account server (`site`: its HTTP address). Errors are left for
/// the next day; nothing is retried in a loop.
pub fn send(http: &dyn crate::sync::Http, site: &str, report: &Value) -> Result<(), String> {
    http.post(&format!("{}/telemetry", site.trim_end_matches('/')), "application/json", report.to_string().as_bytes()).map(|_| ())
}

/// Sends feedback from the prompt (anonymous unless `email` is given).
pub fn send_feedback(http: &dyn crate::sync::Http, site: &str, install: &str, edition: &str, better: &str, wanted: &str, email: &str) -> Result<(), String> {
    let body = json!({ "install": install, "edition": edition, "better": better, "wanted": wanted, "email": email });
    http.post(&format!("{}/feedback", site.trim_end_matches('/')), "application/json", body.to_string().as_bytes()).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn community_shares_nothing_until_asked() {
        let t = Telemetry::default();
        assert!(!t.sharing(false));
        assert!(t.sharing(true));
        assert!(t.due(false, "community", "windows", "0.8.1").is_none());
    }

    #[test]
    fn counts_reset_after_sending_and_once_a_day() {
        let mut t = Telemetry { consent: Some(true), first_seen: now_ms(), ..Default::default() };
        t.count("print");
        t.printer("TSPL");
        let r = t.due(false, "community", "windows", "0.8.1").expect("due");
        assert_eq!(r["counts"]["print"], 1);
        assert_eq!(r["printers"]["tspl"], 1);
        t.sent();
        assert!(t.counts.is_empty());
        assert!(t.due(false, "community", "windows", "0.8.1").is_none());
        assert_eq!(t.prints, 1);
    }

    #[test]
    fn feedback_waits_for_a_week_and_ten_prints() {
        let mut t = Telemetry { first_seen: now_ms(), ..Default::default() };
        for _ in 0..10 {
            t.count("print");
        }
        assert!(!t.feedback_due());
        t.first_seen = now_ms() - 8 * DAY_MS;
        assert!(t.feedback_due());
        t.feedback_later();
        assert!(!t.feedback_due());
        t.feedback_later = 0;
        t.feedback_finished();
        assert!(!t.feedback_due());
    }

    #[test]
    fn saved_and_loaded() {
        let dir = std::env::temp_dir().join(format!("lls-telemetry-{}", random_id()));
        let path = dir.join("telemetry.json");
        let mut t = Telemetry::load_from(&path);
        assert!(!t.install_id.is_empty());
        t.consent = Some(false);
        t.save_to(&path);
        let again = Telemetry::load_from(&path);
        assert_eq!(again.install_id, t.install_id);
        assert_eq!(again.consent, Some(false));
        let _ = std::fs::remove_dir_all(dir);
    }
}
