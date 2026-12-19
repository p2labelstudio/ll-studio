//! Printing through another device on the same account (`sync/convex/relay.ts`).
//!
//! A device with printers (the host) calls [`Cloud::relay_publish`] every few seconds
//! while LL Studio is open; it lists the printers it reaches and gets the jobs waiting
//! for it. Another device lists them with [`Cloud::relay_printers`] and sends a job with
//! [`Cloud::relay_send`]: the label itself (a project, data and pictures included) plus
//! which pages and how many copies. The host prints it with its own printer settings.

use super::{uint, Cloud, Http};
use crate::model::Project;
use serde_json::{json, Value};
use std::time::Duration;

/// A printer a host offers.
#[derive(Clone, Debug, PartialEq)]
pub struct Shared {
    /// The host's own id for it (a Windows printer name, a phone printer's id).
    pub id: String,
    pub name: String,
    /// How the host reaches it: "usb", "bluetooth", "network", "windows", …
    pub kind: String,
    pub dpi: u32,
}

/// Another device on the account and the printers it offers.
#[derive(Clone, Debug)]
pub struct RemoteDevice {
    pub host: String,
    pub device: String,
    /// "windows" or "android".
    pub platform: String,
    pub online: bool,
    /// Last check-in (ms since 1970).
    pub seen: u64,
    pub printers: Vec<Shared>,
}

/// A job waiting for this device.
#[derive(Clone, Debug)]
pub struct Waiting {
    pub id: String,
    pub printer: String,
    pub name: String,
    pub from: String,
    pub labels: u32,
}

/// A job this device took on: the label and how to print it.
pub struct Claimed {
    /// The project as JSON.
    pub project: Vec<u8>,
    /// `pages`, `copies` and, when set, `alignment`, `speed`, `rotate`.
    pub options: Value,
    pub printer: String,
    pub name: String,
    pub from: String,
}

/// Where a sent job is.
#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    /// "queued", "printing", "done", "failed" or "cancelled".
    pub state: String,
    pub message: Option<String>,
    /// Whether the host has checked in lately.
    pub online: bool,
}

impl Status {
    pub fn finished(&self) -> bool {
        matches!(self.state.as_str(), "done" | "failed" | "cancelled")
    }
}

/// How long a host waits between check-ins: often while someone on the account is
/// choosing or using a remote printer, rarely otherwise.
pub fn check_in_every(busy: bool) -> Duration {
    Duration::from_millis(if busy { 2500 } else { 15_000 })
}

fn shared(v: &Value) -> Shared {
    Shared {
        id: v["id"].as_str().unwrap_or("").to_string(),
        name: v["name"].as_str().unwrap_or("Printer").to_string(),
        kind: v["kind"].as_str().unwrap_or("").to_string(),
        dpi: uint(&v["dpi"]).unwrap_or(203) as u32,
    }
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

impl Cloud {
    fn relay(
        &self,
        http: &dyn Http,
        kind: &str,
        name: &str,
        mut args: Value,
    ) -> Result<Value, String> {
        if !self.signed_in() {
            return Err("Sign in to use your other devices' printers".into());
        }
        args["token"] = json!(self.state.token);
        self.call(http, kind, &format!("relay:{name}"), args)
    }

    /// Host check-in: offers `printers` (none withdraws them) and returns the jobs
    /// waiting here, and whether to check in often.
    pub fn relay_publish(
        &self,
        http: &dyn Http,
        platform: &str,
        printers: &[Shared],
    ) -> Result<(Vec<Waiting>, bool), String> {
        if printers.is_empty() {
            self.relay(http, "mutation", "withdraw", json!({}))?;
            return Ok((Vec::new(), false));
        }
        let list: Vec<Value> = printers
            .iter()
            .map(|p| json!({ "id": p.id, "name": p.name, "kind": p.kind, "dpi": p.dpi }))
            .collect();
        let reply = self.relay(
            http,
            "mutation",
            "publish",
            json!({ "platform": platform, "printers": list }),
        )?;
        let jobs = reply["jobs"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|j| Waiting {
                id: text(&j["id"]),
                printer: text(&j["printer"]),
                name: text(&j["name"]),
                from: text(&j["from"]),
                labels: uint(&j["labels"]).unwrap_or(1) as u32,
            })
            .collect();
        Ok((jobs, reply["busy"].as_bool().unwrap_or(false)))
    }

    /// The account's other devices that offer printers.
    pub fn relay_printers(&self, http: &dyn Http) -> Result<Vec<RemoteDevice>, String> {
        let reply = self.relay(http, "mutation", "printers", json!({}))?;
        Ok(reply
            .as_array()
            .into_iter()
            .flatten()
            .map(|d| RemoteDevice {
                host: text(&d["host"]),
                device: text(&d["device"]),
                platform: text(&d["platform"]),
                online: d["online"].as_bool().unwrap_or(false),
                seen: uint(&d["seen"]).unwrap_or(0),
                printers: d["printers"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(shared)
                    .collect(),
            })
            .collect())
    }

    /// Sends a label to another device's printer. `project` is the project as JSON;
    /// `options` holds `pages` and `copies`. Returns the job id, and whether that
    /// device is online.
    #[allow(clippy::too_many_arguments)]
    pub fn relay_send(
        &self,
        http: &dyn Http,
        host: &str,
        printer: &str,
        project: &[u8],
        name: &str,
        labels: u32,
        options: &Value,
    ) -> Result<(String, bool), String> {
        if !self.signed_in() {
            return Err("Sign in to use your other devices' printers".into());
        }
        let encoded = options.to_string();
        check_size(&encoded)?;
        selection(options)?;
        let stored = self.upload(http, project)?;
        let reply = self.relay(
            http,
            "mutation",
            "send",
            json!({ "host": host, "printer": printer, "storageId": stored, "name": name, "labels": labels, "options": encoded }),
        )?;
        Ok((
            text(&reply["id"]),
            reply["online"].as_bool().unwrap_or(false),
        ))
    }

    /// Takes on a waiting job; `None` when it was cancelled or taken already.
    pub fn relay_claim(&self, http: &dyn Http, id: &str) -> Result<Option<Claimed>, String> {
        let reply = self.relay(http, "mutation", "claim", json!({ "id": id }))?;
        if reply.is_null() {
            return Ok(None);
        }
        // A non-null claim has already moved the job to "printing".
        let result = Self::read_claim(http, &reply);
        if let Err(message) = &result {
            let _ = self.relay_finish(http, id, false, message);
        }
        result.map(Some)
    }

    fn read_claim(http: &dyn Http, reply: &Value) -> Result<Claimed, String> {
        let encoded = reply["options"]
            .as_str()
            .ok_or("Missing remote print options")?;
        check_size(encoded)?;
        let options = serde_json::from_str(encoded).map_err(|_| "Invalid remote print options")?;
        selection(&options)?;
        let url = reply["url"]
            .as_str()
            .ok_or("The label for this print is gone")?;
        let project = http
            .get(url)
            .map_err(|e| format!("Could not fetch the label: {e}"))?;
        Ok(Claimed {
            project,
            options,
            printer: text(&reply["printer"]),
            name: text(&reply["name"]),
            from: text(&reply["from"]),
        })
    }

    /// Reports how a job this device took on went.
    pub fn relay_finish(
        &self,
        http: &dyn Http,
        id: &str,
        ok: bool,
        message: &str,
    ) -> Result<(), String> {
        self.relay(
            http,
            "mutation",
            "finish",
            json!({ "id": id, "ok": ok, "message": message }),
        )
        .map(|_| ())
    }

    /// Takes back a sent job that has not started printing.
    pub fn relay_cancel(&self, http: &dyn Http, id: &str) -> Result<(), String> {
        self.relay(http, "mutation", "cancel", json!({ "id": id }))
            .map(|_| ())
    }

    /// Where a sent job is.
    pub fn relay_status(&self, http: &dyn Http, id: &str) -> Result<Option<Status>, String> {
        let reply = self.relay(http, "query", "job", json!({ "id": id }))?;
        if reply.is_null() {
            return Ok(None);
        }
        Ok(Some(Status {
            state: text(&reply["status"]),
            message: reply["message"].as_str().map(str::to_string),
            online: reply["online"].as_bool().unwrap_or(false),
        }))
    }
}

// The cloud relay's JavaScript string limit counts UTF-16 code units.
fn check_size(encoded: &str) -> Result<(), String> {
    if encoded.encode_utf16().count() > 20_000 {
        return Err("Remote print selection is too large. Select fewer pages.".into());
    }
    Ok(())
}

/// Convex can return floats. Never round a fractional page or copy count.
fn whole(value: &Value) -> Option<u32> {
    let n = value.as_f64()?;
    (n.fract() == 0. && (0.0..=u32::MAX as f64).contains(&n)).then_some(n as u32)
}

/// A selection is indivisible. Keep its order and any intentional repetitions.
pub fn pages(options: &Value) -> Result<Vec<usize>, String> {
    options["pages"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or("No pages selected for printing")?
        .iter()
        .map(|v| {
            whole(v)
                .map(|n| n as usize)
                .ok_or_else(|| "Invalid print page".into())
        })
        .collect()
}

pub struct Selection {
    pub pages: Vec<usize>,
    pub copies: u32,
    pub alignment: bool,
}

/// Shared by cloud and LAN hosts. Only an explicit ruler request can replace a label.
pub fn selection(options: &Value) -> Result<Selection, String> {
    let pages = pages(options)?;
    let copies = whole(&options["copies"])
        // The desktop collapses Labels (1..9999) x Copies (1..999)
        // into a single count for static labels only.
        .filter(|n| {
            (1..=999).contains(n)
                || (pages == [0]
                    && *n <= 9999 * 999
                    && *n > 999
                    && (1..=999).any(|c| n % c == 0 && n / c <= 9999))
        })
        .ok_or("Invalid remote print copy count")?;
    let alignment = match options.get("alignment") {
        None => false,
        Some(value) => value.as_bool().ok_or("Invalid remote print alignment")?,
    };
    if alignment && (pages != [0] || copies > 999) {
        return Err("Invalid alignment sheet selection".into());
    }
    Ok(Selection {
        pages,
        copies,
        alignment,
    })
}

impl Selection {
    pub fn check_bounds(&self, project: &Project) -> Result<(), String> {
        let counters = project.elements.iter().any(|e| {
            e.content.contains("{{#}}")
                || e.content.contains("{{serial:")
                || e.content.contains("{{count:")
        });
        if self.copies > 999 && (project.data.is_some() || counters) {
            return Err("Invalid copy count for variable labels".into());
        }
        let total = project.records().div_ceil(project.grid.count().max(1));
        if self.pages.iter().all(|page| *page < total) {
            return Ok(());
        }
        // Desktop's print_dialog::plan can generate a fresh counter run longer
        // than the saved series. It always sends exactly 0..repeat.
        if project.data.is_none()
            && self.pages.len() <= 9999
            && self.pages.iter().copied().eq(0..self.pages.len())
            && counters
        {
            return Ok(());
        }
        Err("A selected page is outside the remote label".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// Answers like the service, recording what was asked.
    struct Canned {
        asked: RefCell<Vec<Value>>,
        claim_options: Value,
    }
    impl Http for Canned {
        fn post(&self, url: &str, _ct: &str, body: &[u8]) -> Result<Vec<u8>, String> {
            if url == "upload:1" {
                return Ok(br#"{"storageId":"st1"}"#.to_vec());
            }
            let req: Value = serde_json::from_slice(body).unwrap();
            self.asked.borrow_mut().push(req.clone());
            let value = match req["path"].as_str().unwrap() {
                "sync:uploadUrl" => json!("upload:1"),
                "relay:publish" => {
                    json!({ "jobs": [{ "id": "j1", "printer": "4B", "name": "MRP", "from": "Pixel", "labels": 3.0 }], "busy": true })
                }
                "relay:printers" => {
                    json!([{ "host": "s2", "device": "PC", "platform": "windows", "online": true, "seen": 1.7e12, "printers": [{ "id": "4B", "name": "4BARCODE", "kind": "windows", "dpi": 203.0 }] }])
                }
                "relay:send" => json!({ "id": "j1", "online": true, "device": "PC" }),
                "relay:claim" => {
                    json!({ "url": "file:label", "options": self.claim_options, "printer": "4B", "name": "MRP", "from": "Pixel" })
                }
                "relay:job" => json!({ "status": "done", "message": "Sent", "online": true }),
                _ => Value::Null,
            };
            Ok(json!({ "status": "success", "value": value })
                .to_string()
                .into_bytes())
        }
        fn get(&self, url: &str) -> Result<Vec<u8>, String> {
            assert_eq!(url, "file:label");
            Ok(b"{\"name\":\"MRP\"}".to_vec())
        }
    }

    fn client(name: &str) -> (Cloud, Canned, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("ls-relay-{name}-{}", std::process::id()));
        let mut cloud = Cloud::open(dir.clone());
        cloud.set_server("https://sync.example.test").unwrap();
        cloud.state.token = "tok".into();
        let http = Canned {
            asked: RefCell::new(Vec::new()),
            claim_options: json!(r#"{"pages":[0.0,2.0],"copies":2.0}"#),
        };
        (cloud, http, dir)
    }

    fn job_options(count: usize) -> Value {
        json!({ "pages": (0..count).collect::<Vec<_>>(), "copies": 1, "alignment": false })
    }

    #[test]
    fn send_checks_the_complete_selection_before_uploading() {
        let (cloud, http, dir) = client("send");
        let send = |options: &Value| {
            cloud.relay_send(&http, "host", "printer", b"{}", "label", 1, options)
        };
        assert!(send(&job_options(5000)).is_err());
        assert!(send(&json!({ "pages": [0, 1.5], "copies": 1 })).is_err());
        assert!(http.asked.borrow().is_empty());
        let valid = job_options(4000);
        send(&valid).unwrap();
        let asked = http.asked.borrow();
        assert_eq!(asked.last().unwrap()["args"]["options"], valid.to_string());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn option_limit_matches_javascript_string_length() {
        let mut encoded = "😀".repeat(10_000);
        assert!(check_size(&encoded).is_ok());
        encoded.push('a');
        assert!(check_size(&encoded).is_err());
    }

    #[test]
    fn invalid_claims_are_finished_as_failed_before_download() {
        let (cloud, mut http, dir) = client("claim");
        let oversized = job_options(5000).to_string();
        for invalid in [
            Value::Null,
            json!("{}"),
            json!(&oversized[..20_000]),
            json!(oversized),
            json!(r#"{"pages":[1,null],"copies":1}"#),
        ] {
            http.claim_options = invalid;
            assert!(cloud.relay_claim(&http, "j1").is_err());
            let asked = http.asked.take();
            assert_eq!(asked.len(), 2);
            assert_eq!(asked[1]["path"], "relay:finish");
            assert_eq!(asked[1]["args"]["id"], "j1");
            assert_eq!(asked[1]["args"]["ok"], false);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn selection_rejects_invalid_fields_without_filtering_or_rounding() {
        for invalid in [
            json!({"pages": [], "copies": 1}),
            json!({"pages": [0, -1], "copies": 1}),
            json!({"pages": [0, 4294967296_u64], "copies": 1}),
            json!({"pages": [0], "copies": 1.1}),
            json!({"pages": [0], "copies": 0}),
            json!({"pages": [0], "copies": 9999 * 999 + 1}),
            json!({"pages": [0,1], "copies": 1000}),
            json!({"pages": [0], "alignment": "true", "copies": 1}),
            json!({"pages": [1], "alignment": true, "copies": 1}),
        ] {
            assert!(selection(&invalid).is_err(), "{invalid}");
        }
        let mut project = Project {
            series: 3,
            ..Default::default()
        };
        project.grid.columns = 2;
        let bulk = selection(&json!({"pages":[0],"copies":1000})).unwrap();
        assert!(bulk.check_bounds(&Project::default()).is_ok());
        assert_eq!(bulk.copies, 1000);
        let selected = selection(&json!({"pages": [1.0, 0, 1], "copies": 2.0})).unwrap();
        assert_eq!(selected.pages, [1, 0, 1]);
        selected.check_bounds(&project).unwrap();
        let run = selection(&job_options(3)).unwrap();
        assert!(run.check_bounds(&project).is_err());
        project.elements[0].content = "{{#}}".into();
        run.check_bounds(&project).unwrap();
    }

    #[test]
    fn host_and_sender_calls_read_the_service_answers() {
        let (cloud, http, dir) = client("calls");

        let devices = cloud.relay_printers(&http).unwrap();
        assert_eq!(
            (
                devices[0].device.as_str(),
                devices[0].printers[0].dpi,
                devices[0].seen
            ),
            ("PC", 203, 1_700_000_000_000)
        );
        let (id, online) = cloud
            .relay_send(
                &http,
                "s2",
                "4B",
                b"{}",
                "MRP",
                3,
                &json!({ "pages": [0, 2], "copies": 2 }),
            )
            .unwrap();
        assert_eq!((id.as_str(), online), ("j1", true));
        let sent = http.asked.borrow().last().unwrap().clone();
        assert_eq!(
            (
                sent["args"]["storageId"].as_str(),
                sent["args"]["token"].as_str()
            ),
            (Some("st1"), Some("tok"))
        );

        let me = [Shared {
            id: "4B".into(),
            name: "4BARCODE".into(),
            kind: "windows".into(),
            dpi: 203,
        }];
        let (jobs, busy) = cloud.relay_publish(&http, "windows", &me).unwrap();
        assert!(busy);
        assert_eq!((jobs[0].labels, jobs[0].from.as_str()), (3, "Pixel"));
        let job = cloud.relay_claim(&http, "j1").unwrap().unwrap();
        let selected = selection(&job.options).unwrap();
        assert_eq!(
            (selected.pages, selected.copies, job.project.as_slice()),
            (vec![0, 2], 2, &b"{\"name\":\"MRP\"}"[..])
        );
        assert!(cloud.relay_status(&http, "j1").unwrap().unwrap().finished());

        // No printers left: the host withdraws instead of publishing an empty list.
        cloud.relay_publish(&http, "windows", &[]).unwrap();
        assert_eq!(
            http.asked.borrow().last().unwrap()["path"],
            "relay:withdraw"
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
