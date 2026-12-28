//! Local privacy choices and the optional feedback prompt. Usage events are
//! handled in analytics.rs. Old count-only consent is not Community opt-in.
use serde::{Deserialize, Serialize};
use serde_json::json;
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
    /// Local seed for account-scoped visitor IDs.
    pub install_id: String,
    /// None: not asked yet; Some(true/false): the person's choice.
    pub consent: Option<bool>,
    #[serde(default)]
    pub community_analytics: Option<bool>,
    #[serde(default)]
    pub guide_done: bool,
    /// The step the first-run guide was left at (1 is the first), 0 when it is not under way.
    #[serde(default)]
    pub guide_step: u8,
    /// First time the app ran (ms).
    pub first_seen: u64,
    /// Prints ever, for the feedback prompt (kept on the device).
    pub prints: u64,
    /// Feedback: sent or "don't ask again", and when "later" was chosen.
    pub feedback_done: bool,
    pub feedback_later: u64,
    /// Where this record is kept (not saved in it).
    #[serde(skip)]
    path: Option<PathBuf>,
}

pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub(crate) fn random_id() -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(now_ms().to_le_bytes());
    h.update(std::process::id().to_le_bytes());
    let here = 0u8;
    h.update((&here as *const u8 as usize).to_le_bytes());
    h.update(format!("{:?}", std::thread::current().id()).as_bytes());
    h.finalize()[..12]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn file() -> PathBuf {
    // Tests keep a file of their own: never the one of the person whose computer this is.
    if cfg!(test) {
        return std::env::temp_dir().join(format!("ll-test-telemetry-{}.json", std::process::id()));
    }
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
        let mut t: Telemetry = std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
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

    /// Whether usage may be shared. Never before the person was asked, in either edition.
    pub fn sharing(&self, official: bool) -> bool {
        if official {
            self.consent == Some(true)
        } else {
            self.community_analytics == Some(true)
        }
    }

    pub fn set_sharing(&mut self, official: bool, on: bool) {
        if official {
            self.consent = Some(on);
        } else {
            self.community_analytics = Some(on);
        }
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

/// Sends feedback from the prompt (anonymous unless `email` is given).
pub fn send_feedback(
    http: &dyn crate::sync::Http,
    site: &str,
    install: &str,
    edition: &str,
    better: &str,
    wanted: &str,
    email: &str,
) -> Result<(), String> {
    let body = json!({ "install": install, "edition": edition, "better": better, "wanted": wanted, "email": email });
    http.post(
        &format!("{}/feedback", site.trim_end_matches('/')),
        "application/json",
        body.to_string().as_bytes(),
    )
    .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_shared_until_asked() {
        let t = Telemetry::default();
        assert!(!t.sharing(false) && !t.sharing(true));
        let mut old = Telemetry {
            consent: Some(false),
            ..Default::default()
        };
        assert!(!old.sharing(true));
        old.set_sharing(false, true);
        assert!(old.sharing(false));
        assert!(!old.sharing(true));
        old.set_sharing(true, true);
        assert!(old.sharing(true));
    }

    #[test]
    fn feedback_waits_for_a_week_and_ten_prints() {
        let mut t = Telemetry {
            first_seen: now_ms(),
            ..Default::default()
        };
        t.prints = 10;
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
        t.set_sharing(false, true);
        t.guide_done = true;
        t.save_to(&path);
        let again = Telemetry::load_from(&path);
        assert_eq!(again.install_id, t.install_id);
        assert_eq!(again.consent, Some(false));
        assert!(again.sharing(false) && again.guide_done);
        let _ = std::fs::remove_dir_all(dir);
    }
}
