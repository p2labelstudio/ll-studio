//! One allowlist for both native clients. No event accepts arbitrary text or metadata.
use crate::telemetry::Telemetry;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::OnceLock;

const CONFIG: (&str, &str, &str) = include!(concat!(env!("OUT_DIR"), "/tracker.rs"));

pub struct Client<'a> {
    pub official: bool,
    pub platform: &'a str,
    pub email: &'a str,
}

/// A new visitor per account on shared terminals. Never identify a signed-out
/// visitor using a previous account's key or reuse its session.
fn id(seed: &str, email: &str) -> String {
    let hash = Sha256::digest(format!("{seed}\n{email}"));
    hash[..16].iter().map(|b| format!("{b:02x}")).collect()
}

impl Client<'_> {
    pub fn event(&self, t: &Telemetry, name: &str, detail: &str, count: u64) -> Option<Value> {
        if !t.sharing(self.official) {
            return None;
        }
        let surface = if self.platform == "android" {
            "android"
        } else {
            "desktop"
        };
        let mut payload = json!({
            "platform": self.platform, "surface": surface, "version": env!("CARGO_PKG_VERSION"),
            "edition": if self.official { "official" } else { "community" }
        });
        match name {
            "app_opened" | "signed_up" | "signed_in" | "signed_out" | "label_created"
            | "label_saved" | "sync_failed" | "app_crashed" => {}
            "printed" => {
                payload["count"] = json!(count);
                payload["printerKind"] = json!(match detail {
                    "gdi" | "tspl" | "zpl" | "epl" | "cpcl" | "escpos" | "usb" | "ble"
                    | "bluetooth" | "tcp" | "ipp" | "remote" | "system" => detail,
                    _ => "other",
                });
            }
            "imported" if matches!(detail, "bartender" | "weprint" | "csv" | "excel" | "other") => {
                payload["format"] = json!(detail)
            }
            "update_result"
                if matches!(
                    detail,
                    "available" | "current" | "failed" | "installed" | "downloaded"
                ) =>
            {
                payload["result"] = json!(detail)
            }
            "guide_step" | "guide_skipped" | "guide_finished" if (1..=4).contains(&count) => {
                payload["step"] = json!(count)
            }
            _ => return None,
        }
        let email = self.email.trim().to_lowercase();
        static SESSION: OnceLock<String> = OnceLock::new();
        let session = SESSION.get_or_init(crate::telemetry::random_id);
        let visitor = id(&t.install_id, &email);
        let mut event = json!({
            "type": name, "projectId": CONFIG.1, "visitorId": visitor,
            "sessionId": id(session, &email), "timestamp": crate::telemetry::now_ms(),
            "url": format!("https://p2label.com/apps/{surface}"), "payload": payload
        });
        if !email.is_empty() {
            event["userKey"] = json!(email);
        }
        Some(event)
    }
}

/// The SDK's identify request and events batch. Debug and test builds never
/// send real events, even when built from a checkout with production settings.
pub fn requests(event: Value) -> Option<Value> {
    let (base, project, key) = CONFIG;
    if cfg!(any(test, debug_assertions))
        || base.trim_end_matches('/') != "https://api.lumevo.in"
        || project.is_empty()
        || key.is_empty()
    {
        return None;
    }
    let mut result = json!({"key":key, "base":base.trim_end_matches('/')});
    if let Some(user) = event["userKey"].as_str() {
        if matches!(
            event["type"].as_str(),
            Some("signed_in" | "signed_up" | "app_opened")
        ) {
            result["identify"] = json!({"visitorId":event["visitorId"],"traits":{"userId":user}});
        }
    }
    result["events"] = json!({"events":[event],"sdkVersion":"1.0.0"});
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn community_consent_and_account_boundaries() {
        let mut t = Telemetry::default();
        t.consent = Some(true);
        let mut client = Client {
            official: false,
            platform: "android",
            email: " User@Example.org ",
        };
        assert!(client.event(&t, "app_opened", "", 0).is_none());
        t.set_sharing(false, true);
        let e = client.event(&t, "printed", "192.0.2.1", 3).unwrap();
        assert_eq!(e["userKey"], "user@example.org");
        assert_eq!(e["payload"]["count"], 3);
        assert_eq!(e["payload"]["printerKind"], "other");
        assert!(!e.to_string().contains("192.0.2.1"));
        assert!(client.event(&t, "imported", "secret.csv", 0).is_none());
        assert!(client.event(&t, "unknown", "", 0).is_none());
        client.email = "";
        let anon = client.event(&t, "app_opened", "", 0).unwrap();
        assert!(anon.get("userKey").is_none());
        assert_ne!(anon["visitorId"], e["visitorId"]);
        assert_ne!(anon["sessionId"], e["sessionId"]);
        t.set_sharing(false, false);
        assert!(client.event(&t, "signed_in", "", 0).is_none());
        assert!(requests(e).is_none());
    }
}
