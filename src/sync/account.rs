//! Plans, teams and the station meter (`sync/convex/plan.ts`, `team.ts`, `billing.ts`,
//! `audit.ts`), shared by the desktop and phone apps.
//!
//! The plan is fetched with [`Cloud::refresh_plan`] and cached on disk, so the app keeps
//! working offline for 14 days on what it last knew ([`Cloud::plan`]); after that, or
//! without an account, it behaves like the Free plan. Before each print the app asks
//! [`Cloud::check_print`]: a device is a print station of the plan once it prints, and the print
//! goes into the organization's audit log.

use super::{now_ms, uint, Cloud, Http};
use serde_json::{json, Value};
use std::collections::BTreeSet;

const DAY: u64 = 86_400_000;
/// Offline grace when the service never said (it normally sends `validUntil`).
const GRACE: u64 = 14 * DAY;

/// What the app may do now: the plan as last fetched, or Free when unknown or too old.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// free, solo, team, business or enterprise.
    pub id: String,
    pub name: String,
    /// internal, subscription, trial, free; "offline" when grace ran out, "none" signed out.
    pub source: String,
    pub trial_days_left: u32,
    /// owner, admin, editor or print.
    pub role: String,
    pub org_name: String,
    /// Limits: `None` is unlimited. Stations are the computers and phones that print on
    /// printers of their own, each on any number of them.
    pub stations: Option<u32>,
    pub editors: Option<u32>,
    pub templates: Option<u32>,
    pub history_days: u32,
    pub sync: bool,
    pub remote_printing: bool,
    pub shared_library: bool,
    pub audit: bool,
    /// Schedules, webhooks, the Print API and file drop.
    pub automation: bool,
    pub team: bool,
    pub can_design: bool,
    pub can_manage: bool,
    pub can_bill: bool,
    pub stations_used: u32,
    /// Whether this device may print on the plan: it is a station, or there is room for one.
    pub station: bool,
    pub editors_used: u32,
    pub print_only: u32,
    pub devices_flagged: bool,
    /// When this was fetched (ms), 0 if never.
    pub checked: u64,
    /// Working from a cached answer (the service was not reached lately).
    pub offline: bool,
}

impl Plan {
    /// The Free plan, used without an account or when the cached plan is too old.
    pub fn free(source: &str) -> Self {
        Self {
            id: "free".into(),
            name: "Free".into(),
            source: source.into(),
            trial_days_left: 0,
            role: "owner".into(),
            org_name: String::new(),
            stations: Some(1),
            editors: Some(1),
            templates: Some(3),
            history_days: 0,
            sync: false,
            remote_printing: false,
            shared_library: false,
            audit: false,
            automation: false,
            team: false,
            can_design: true,
            can_manage: false,
            can_bill: true,
            stations_used: 0,
            station: true,
            editors_used: 1,
            print_only: 0,
            devices_flagged: false,
            checked: 0,
            offline: false,
        }
    }

    /// No account: everything on this device, without limits (limits belong to accounts
    /// on LL Studio Cloud). Nothing syncs and nothing is sold.
    pub fn device() -> Self {
        Self {
            id: "device".into(),
            name: "This device".into(),
            stations: None,
            editors: None,
            templates: None,
            can_bill: false,
            ..Self::free("none")
        }
    }

    fn from_status(v: &Value, now: u64) -> Self {
        let limit = |k: &str| uint(&v["limits"][k]).map(|n| n as u32);
        let feature = |k: &str| v["features"][k].as_bool().unwrap_or(false);
        let checked = uint(&v["checked"]).unwrap_or(0);
        Self {
            id: v["plan"]["id"].as_str().unwrap_or("free").into(),
            name: v["plan"]["name"].as_str().unwrap_or("Free").into(),
            source: v["source"].as_str().unwrap_or("free").into(),
            trial_days_left: uint(&v["trialDaysLeft"]).unwrap_or(0) as u32,
            role: v["role"].as_str().unwrap_or("owner").into(),
            org_name: v["org"]["name"].as_str().unwrap_or("").into(),
            stations: limit("stations"),
            editors: limit("editors"),
            templates: limit("templates"),
            history_days: limit("historyDays").unwrap_or(0),
            sync: feature("sync"),
            remote_printing: feature("remotePrinting"),
            shared_library: feature("sharedLibrary"),
            audit: v["can"]["audit"].as_bool().unwrap_or(false),
            automation: feature("automation"),
            team: v["features"]["roles"].as_str().is_some_and(|r| r != "none"),
            can_design: v["can"]["design"].as_bool().unwrap_or(true),
            can_manage: v["can"]["manageMembers"].as_bool().unwrap_or(false),
            can_bill: v["can"]["billing"].as_bool().unwrap_or(false),
            stations_used: uint(&v["usage"]["stations"]["used"]).unwrap_or(0) as u32,
            station: v["station"].as_bool().unwrap_or(true),
            editors_used: uint(&v["usage"]["editors"]["used"]).unwrap_or(1) as u32,
            print_only: uint(&v["usage"]["printOnly"]).unwrap_or(0) as u32,
            devices_flagged: v["usage"]["devices"]["flagged"].as_bool().unwrap_or(false),
            checked,
            offline: now.saturating_sub(checked) > DAY,
        }
    }

    /// Whether more stations can be bought for this plan, rather than a bigger one.
    pub fn takes_stations(&self) -> bool {
        self.source == "subscription" && matches!(self.id.as_str(), "team" | "business")
    }

    /// "Business trial · 9 days left", "Solo", "Free".
    pub fn title(&self) -> String {
        match self.source.as_str() {
            "trial" => format!(
                "{} trial · {} day{} left",
                self.name,
                self.trial_days_left,
                if self.trial_days_left == 1 { "" } else { "s" }
            ),
            _ => self.name.clone(),
        }
    }

    /// Whether other people work in this organization, sharing its labels.
    pub fn in_team(&self) -> bool {
        self.shared_library && self.editors_used + self.print_only > 1
    }

    /// "1 of 2", "3 of unlimited".
    pub fn of(used: u32, limit: Option<u32>) -> String {
        match limit {
            Some(l) => format!("{used} of {l}"),
            None => format!("{used} (unlimited)"),
        }
    }

    /// Whether a label at this position (newest first) may be changed: on a plan with a
    /// label limit, labels beyond it are read-only (they can still be opened and printed).
    pub fn template_editable(&self, index: usize) -> bool {
        self.can_design && self.templates.is_none_or(|t| index < t as usize)
    }

    /// Whether another label may be added when `count` exist.
    pub fn may_add_template(&self, count: usize) -> bool {
        self.can_design && self.templates.is_none_or(|t| count < t as usize)
    }
}

/// The identity of a physical printer, the same whichever device or link reaches it: a
/// Bluetooth printer counts once whether the PC (BLE) or the phone (Classic) prints on it.
/// `address` is a direct-printer address (`ble://…`, `tcp://…`, `usb://…`, `com://…`,
/// `ipp://…`) or a Windows printer name.
pub fn printer_key(address: &str) -> String {
    let a = address.trim();
    let lower = a.to_lowercase();
    let (scheme, rest) = lower.split_once("://").unwrap_or(("", lower.as_str()));
    let rest = rest.split('?').next().unwrap_or(rest).trim_end_matches('/');
    match scheme {
        "ble" | "bt" | "bluetooth" | "spp" => format!("bt:{}", rest.replace('-', ":")),
        "tcp" | "ipp" | "ipps" | "http" | "https" => {
            // The host is the printer; the port and path are only how it is reached.
            let host = rest.split('/').next().unwrap_or(rest);
            let host = host
                .rsplit_once(':')
                .filter(|(_, p)| p.chars().all(|c| c.is_ascii_digit()))
                .map_or(host, |(h, _)| h);
            format!("net:{host}")
        }
        "usb" => format!("usb:{rest}"),
        "com" => format!("com:{rest}"),
        "" if is_mac(rest) => format!("bt:{}", rest.replace('-', ":")),
        _ => format!("win:{lower}"),
    }
}

fn is_mac(s: &str) -> bool {
    let parts: Vec<&str> = s.split([':', '-']).collect();
    parts.len() == 6
        && parts
            .iter()
            .all(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_hexdigit()))
}

/// The answer to "may this device print?".
#[derive(Clone, Debug, PartialEq)]
pub enum PrintCheck {
    Allowed,
    /// The plan's stations are all taken by others: offer to add one (or upgrade).
    StationLimit {
        used: u32,
        limit: u32,
    },
    /// Removed from the plan lately: it cannot print on it until `until` (ms).
    Removed {
        until: u64,
    },
}

/// Messages for the plan and team error codes the service sends.
pub fn friendly(code: &str) -> Option<&'static str> {
    Some(match code {
        "role" => "Your role in this team does not allow that. Ask the team's owner or an admin.",
        "plan:sync" => "Cloud sync is part of the Solo plan and up.",
        "plan:remotePrinting" => "Printing through your other devices is part of the Team plan and up.",
        "plan:sharedLibrary" => "The shared team library is part of the Team plan and up.",
        "plan:roles" => "Inviting people is part of the Team plan and up.",
        "plan:audit" => "The print log is part of the Team plan and up.",
        "limit:editors" => "All editor seats are taken. Add an editor to the plan, or invite them as print-only.",
        "limit:stations" => "All print stations on your plan are in use. Add a station to the plan, or remove one you no longer use.",
        "limit:releases" => "Three print stations were already removed from the plan in the last 30 days. Add a station to the plan instead.",
        "bad_code" => "That code is not valid or has expired.",
        "wrong_account" => "This invitation was sent to another email address. Sign in with that one to accept it.",
        "already_member" => "They are already in the team.",
        "bad_role" => "That role is not available on this plan.",
        "not_member" => "They are not in this team.",
        "owner_cannot_leave" => "Hand the team to someone else before leaving it.",
        "transfer_first" => "You own a team with other people in it. Hand it over first (Team > Make owner), then delete the account.",
        "cancel_subscription_first" => "Cancel your subscription and any add-ons in Manage billing. Wait for cancellation to finish before deleting your account.",
        _ => return None,
    })
}

impl Cloud {
    fn plan_path(&self) -> std::path::PathBuf {
        self.dir.join("plan.json")
    }

    fn cached_status(&self) -> Option<Value> {
        std::fs::read(self.plan_path())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
    }

    /// The plan to work with now. Signed out: Free. Signed in: the cached plan until its
    /// offline grace ends, then Free until the service is reached again. Never asked yet
    /// (just signed in, offline): the trial everyone starts on.
    pub fn plan(&self) -> Plan {
        if !self.signed_in() {
            return Plan::device();
        }
        let now = now_ms();
        match self.cached_status() {
            Some(v) if v["email"].as_str() == Some(self.state.email.as_str()) => {
                let valid = uint(&v["validUntil"])
                    .unwrap_or_else(|| uint(&v["checked"]).unwrap_or(0) + GRACE);
                // A community server has no limits to fall back to when it is out of reach.
                if now > valid && v["edition"] == "community" {
                    Plan { offline: true, ..Plan::from_status(&v, now) }
                } else if now > valid {
                    Plan::free("offline")
                } else {
                    Plan::from_status(&v, now)
                }
            }
            _ => Plan {
                source: "trial".into(),
                trial_days_left: 14,
                ..Plan::from_status(
                    &json!({ "plan": { "id": "business", "name": "Business" }, "limits": { "stations": 10, "editors": 10, "historyDays": 365 }, "features": { "sync": true, "remotePrinting": true, "sharedLibrary": true, "roles": "full", "automation": true }, "can": { "design": true }, "checked": now }),
                    now,
                )
            },
        }
    }

    /// This device's id among the account's devices and the account's LAN key, for printing
    /// straight to the other devices on the local network. None until the plan was checked
    /// with this account (and after signing out).
    pub fn lan_identity(&self) -> Option<(String, String)> {
        if !self.signed_in() {
            return None;
        }
        let v = self.cached_status()?;
        if v["email"].as_str() != Some(self.state.email.as_str()) {
            return None;
        }
        Some((
            v["device"].as_str()?.to_string(),
            v["lanKey"].as_str()?.to_string(),
        ))
    }

    /// The full status as the service sent it (usage lists and all), for the plan screen.
    pub fn plan_details(&self) -> Option<Value> {
        self.cached_status()
    }

    /// Asks the service for the plan and caches it. Call on start and every few hours.
    pub fn refresh_plan(&mut self, http: &dyn Http) -> Result<Plan, String> {
        let mut status = self.call(
            http,
            "mutation",
            "plan:status",
            json!({ "token": self.state.token }),
        )?;
        // Asked for once per sign-in, and never by a server that counts no stations.
        if status["knowsStation"] == false {
            if let Some(station) = super::station_id(&self.dir) {
                status = self.call(http, "mutation", "plan:status", json!({ "token": self.state.token, "station": station }))?;
            }
        }
        self.keep_status(&status);
        Ok(Plan::from_status(&status, now_ms()))
    }

    fn keep_status(&self, status: &Value) {
        let _ = crate::formats::write_atomic(&self.plan_path(), status.to_string().as_bytes());
    }

    /// Before a print: may this device print on the plan? Also logs the print for the
    /// team's audit. Offline, the last answer decides.
    #[allow(clippy::too_many_arguments)]
    pub fn check_print(
        &mut self,
        http: &dyn Http,
        key: &str,
        name: &str,
        kind: &str,
        label: &str,
        labels: u64,
        copies: u32,
        via: Option<&str>,
    ) -> PrintCheck {
        let plan = self.plan();
        if self.signed_in() {
            let mut args = json!({
                "token": self.state.token,
                "printer": { "key": key, "name": name, "kind": kind },
                "label": label,
                "labels": labels,
                "copies": copies.max(1),
            });
            if let Some(v) = via {
                args["via"] = json!(v);
            }
            if let Ok(r) = self.call(http, "mutation", "plan:print", args) {
                let ok = r["ok"].as_bool().unwrap_or(true);
                // The answer also holds offline, until the plan is asked for again. (Not under the
                // older rule, where it depends on the printer.)
                if let Some(mut status) = self.cached_status().filter(|s| s["usage"]["printers"]["rule"].is_null() && s["station"].as_bool().is_some_and(|b| b != ok)) {
                    status["station"] = json!(ok);
                    self.keep_status(&status);
                }
                return if ok {
                    PrintCheck::Allowed
                } else if r["reason"] == "released" {
                    PrintCheck::Removed {
                        until: uint(&r["until"]).unwrap_or(0),
                    }
                } else {
                    PrintCheck::StationLimit {
                        used: uint(&r["used"]).unwrap_or(0) as u32,
                        limit: uint(&r["limit"]).unwrap_or(0) as u32,
                    }
                };
            }
        }
        match plan.stations {
            Some(limit) if !plan.station => PrintCheck::StationLimit { used: plan.stations_used, limit },
            _ => PrintCheck::Allowed,
        }
    }

    /// Takes a station off the plan so another can print (owners and admins). It cannot
    /// print on the plan for 30 days after, and at most 3 are removed per 30 days.
    pub fn release_station(&mut self, http: &dyn Http, key: &str) -> Result<(), String> {
        self.call(
            http,
            "mutation",
            "plan:releaseStation",
            json!({ "token": self.state.token, "key": key }),
        )?;
        Ok(())
    }

    /// The team: `{ org, role, members: [{id, email, role, joined, you}], invites, roles,
    /// editors: {used, limit}, canManage }`, or null before the first plan check.
    pub fn team(&self, http: &dyn Http) -> Result<Value, String> {
        self.call(
            http,
            "query",
            "team:get",
            json!({ "token": self.state.token }),
        )
    }

    /// Any team change: `invite` {email, role}, `revoke` {id}, `join` {code},
    /// `setRole` {userId, role}, `remove` {userId}, `leave`, `transfer` {userId},
    /// `switchTo` {orgId}, `rename` {name}.
    pub fn team_change(
        &mut self,
        http: &dyn Http,
        what: &str,
        mut args: Value,
    ) -> Result<Value, String> {
        const ALLOWED: [&str; 9] = [
            "invite", "revoke", "join", "setRole", "remove", "leave", "transfer", "switchTo",
            "rename",
        ];
        if !ALLOWED.contains(&what) {
            return Err(format!("Unknown team change “{what}”"));
        }
        if !args.is_object() {
            args = json!({});
        }
        args["token"] = json!(self.state.token);
        let reply = self.call(http, "mutation", &format!("team:{what}"), args)?;
        // Membership changes move the account between organizations: ask again. (The next
        // sync sees the other workspace by itself.)
        let _ = self.refresh_plan(http);
        Ok(reply)
    }

    /// Calls a function of the service that needs no account (`args` as given).
    pub fn call_public(&self, http: &dyn Http, kind: &str, path: &str, args: Value) -> Result<Value, String> {
        self.call(http, kind, path, args)
    }

    /// Calls any function of the service as this account: `token` is added to `args`.
    /// For editions that use functions this library has no method for.
    pub fn call_authed(&self, http: &dyn Http, kind: &str, path: &str, mut args: Value) -> Result<Value, String> {
        if !self.signed_in() {
            return Err("Sign in first".into());
        }
        args["token"] = json!(self.state.token);
        self.call(http, kind, path, args)
    }
}

/// Keys of printers in a list, deduplicated (the same printer reached two ways counts once).
pub fn distinct_printers<'a>(addresses: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    addresses.into_iter().map(printer_key).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_printer_has_one_key_however_it_is_reached() {
        assert_eq!(
            printer_key("ble://B8:50:44:0E:6E:86"),
            "bt:b8:50:44:0e:6e:86"
        );
        assert_eq!(printer_key("B8-50-44-0E-6E-86"), "bt:b8:50:44:0e:6e:86");
        assert_eq!(
            printer_key("tcp://192.168.1.50:9100"),
            printer_key("ipp://192.168.1.50:631/ipp/print")
        );
        assert_eq!(printer_key("com://COM5?baud=9600"), "com:com5");
        assert_eq!(
            printer_key(r"\\LAPTOP\4BARCODE 4B-2054N"),
            r"win:\\laptop\4barcode 4b-2054n"
        );
        assert_eq!(
            distinct_printers([
                "ble://AA:BB:CC:DD:EE:FF",
                "aa:bb:cc:dd:ee:ff",
                "tcp://10.0.0.2:9100"
            ])
            .len(),
            2
        );
    }

    #[test]
    fn plan_limits_read_only_labels_beyond_the_limit() {
        let free = Plan::free("none");
        assert!(free.template_editable(2));
        assert!(!free.template_editable(3));
        assert!(free.may_add_template(2));
        assert!(!free.may_add_template(3));
        assert_eq!(Plan::of(1, Some(2)), "1 of 2");
        let trial = Plan {
            source: "trial".into(),
            name: "Business".into(),
            trial_days_left: 1,
            ..Plan::free("trial")
        };
        assert_eq!(trial.title(), "Business trial · 1 day left");
    }

    #[test]
    fn the_service_asks_once_which_computer_this_is() {
        use std::cell::RefCell;
        struct Service(RefCell<Vec<Value>>);
        impl Http for Service {
            fn post(&self, _: &str, _: &str, body: &[u8]) -> Result<Vec<u8>, String> {
                let call: Value = serde_json::from_slice(body).unwrap();
                let value = if call["path"] == "plan:print" {
                    json!({ "ok": false, "reason": "limit:stations", "used": 3, "limit": 3 })
                } else {
                    json!({ "email": "a@example.com", "plan": { "id": "team", "name": "Team" }, "limits": { "stations": 3 }, "usage": { "stations": { "used": 3 } },
                        "station": true, "knowsStation": call["args"]["station"].is_string(), "checked": now_ms(), "validUntil": now_ms() + 60_000 })
                };
                self.0.borrow_mut().push(call["args"].clone());
                Ok(json!({ "status": "success", "value": value }).to_string().into_bytes())
            }
            fn get(&self, _: &str) -> Result<Vec<u8>, String> {
                Err("offline".into())
            }
        }
        let dir = std::env::temp_dir().join(format!("ls-station-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut cloud = Cloud::open(dir.clone());
        cloud.set_server("https://example.test").unwrap();
        cloud.adopt_session(&"t".repeat(32), "a@example.com").unwrap();
        let service = Service(RefCell::default());
        cloud.refresh_plan(&service).unwrap();
        let id = crate::sync::station_id(&dir).unwrap();
        assert_eq!((id.len(), crate::sync::station_id(&dir)), (32, Some(id.clone())), "the same each time");
        let sent: Vec<Value> = service.0.take().into_iter().map(|a| a["station"].clone()).collect();
        assert_eq!(sent, [Value::Null, json!(id)]);
        // What the service said about a print also holds offline.
        assert!(cloud.plan().station);
        assert_eq!(cloud.check_print(&service, "usb:1", "A", "usb", "L", 1, 1, None), PrintCheck::StationLimit { used: 3, limit: 3 });
        assert!(!cloud.plan().station);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_station_prints_on_any_printer_and_the_plan_says_if_this_is_one() {
        let status = |station: Value| json!({ "plan": { "id": "team", "name": "Team" }, "limits": { "stations": 3, "printers": null }, "usage": { "stations": { "used": 3 } }, "station": station });
        let other = Plan::from_status(&status(json!(false)), 0);
        assert_eq!((other.stations, other.stations_used, other.station), (Some(3), 3, false));
        assert!(Plan::from_status(&status(json!(true)), 0).station);
        assert!(!other.takes_stations(), "bought for a subscription only");
        assert!(Plan { source: "subscription".into(), ..other }.takes_stations());
        // A community server knows no stations: nothing is limited there.
        let own = Plan::from_status(&json!({ "limits": { "printers": null } }), 0);
        assert_eq!((own.stations, own.station), (None, true));
    }

    #[test]
    fn signed_out_has_no_limits() {
        struct Offline;
        impl Http for Offline {
            fn post(&self, _: &str, _: &str, _: &[u8]) -> Result<Vec<u8>, String> {
                Err("offline".into())
            }
            fn get(&self, _: &str) -> Result<Vec<u8>, String> {
                Err("offline".into())
            }
        }
        let dir = std::env::temp_dir().join(format!("ls-plan-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut cloud = Cloud::open(dir.clone());
        let plan = cloud.plan();
        assert_eq!((plan.id.as_str(), plan.stations, plan.templates, plan.can_bill), ("device", None, None, false));
        for (key, name) in [("bt:aa", "A"), ("net:10.0.0.9", "B"), ("usb:1", "C"), ("win:d", "D")] {
            assert_eq!(cloud.check_print(&Offline, key, name, "network", "L", 1, 1, None), PrintCheck::Allowed);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
