//! Cloud sync for the Android app: the shared sync client from the `label-studio` crate
//! with Android's own HTTP stack (`Net` in Kotlin) as its network.
//!
//! These calls take their own lock, not the engine's, and a sync holds the engine only
//! while it reads and writes the template library, never during network calls. Kotlin
//! calls them from a background thread.
use crate::ENGINE;
use jni::{
    objects::{JByteArray, JClass, JObject, JString, JValue},
    sys::jstring,
    JNIEnv,
};
use label_studio::sync::{
    account::{printer_key, Plan, PrintCheck},
    relay, Cloud, Http,
};
use serde_json::{json, Value};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    sync::Mutex,
};

static CLOUD: Mutex<Option<Cloud>> = Mutex::new(None);

/// Jobs from the account's devices on this network, waiting for the app to print them
/// (`lan_take`), and the ones being printed (answered with `lan_finish`).
struct LanState {
    host: Option<(label_studio::sync::lan::LanHost, String)>,
    waiting: std::collections::VecDeque<(u64, label_studio::sync::lan::LanJob)>,
    printing: Vec<(u64, label_studio::sync::lan::LanJob)>,
    next: u64,
}
static LAN: Mutex<LanState> = Mutex::new(LanState { host: None, waiting: std::collections::VecDeque::new(), printing: Vec::new(), next: 1 });
/// Where the account lives, for calls that open their own handle (a print check must not
/// wait for a sync that holds the shared one).
static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn start(files: &Path) {
    *CLOUD.lock().unwrap_or_else(|e| e.into_inner()) = Some(Cloud::open(files.join("Cloud")));
    *DIR.lock().unwrap_or_else(|e| e.into_inner()) = Some(files.join("Cloud"));
}

/// The plan as the app reads it.
fn plan_json(p: &Plan, details: Option<Value>) -> Value {
    json!({
        "id": p.id, "name": p.name, "title": p.title(), "source": p.source,
        "trialDaysLeft": p.trial_days_left, "role": p.role, "org": p.org_name,
        "stations": p.stations, "editors": p.editors, "templates": p.templates, "historyDays": p.history_days,
        "sync": p.sync, "remotePrinting": p.remote_printing, "sharedLibrary": p.shared_library,
        "audit": p.audit, "team": p.team, "canDesign": p.can_design, "canManage": p.can_manage, "canBill": p.can_bill,
        "stationsUsed": p.stations_used, "editorsUsed": p.editors_used, "printOnly": p.print_only,
        "devicesFlagged": p.devices_flagged, "checked": p.checked, "offline": p.offline,
        "details": details.unwrap_or(Value::Null),
    })
}

/// HTTP through `com.lumevo.labelstudio.core.Net`.
struct JniHttp<'a, 'l> {
    env: RefCell<&'a mut JNIEnv<'l>>,
}

impl JniHttp<'_, '_> {
    fn bytes(&self, result: jni::errors::Result<jni::objects::JValueOwned>) -> Result<Vec<u8>, String> {
        let mut env = self.env.borrow_mut();
        if env.exception_check().unwrap_or(false) {
            // Read the Java exception's message, then clear it so the call can go on.
            let thrown = env.exception_occurred().ok();
            let _ = env.exception_clear();
            let message = thrown
                .and_then(|t| env.call_method(&t, "getMessage", "()Ljava/lang/String;", &[]).ok())
                .and_then(|v| v.l().ok())
                .filter(|o| !o.is_null())
                .and_then(|o| env.get_string(&JString::from(o)).ok().map(String::from));
            let _ = env.exception_clear();
            return Err(message.unwrap_or_else(|| "No connection".into()));
        }
        let object: JObject = result.and_then(|v| v.l()).map_err(|e| e.to_string())?;
        if object.is_null() {
            return Err("No answer".into());
        }
        env.convert_byte_array(JByteArray::from(object)).map_err(|e| e.to_string())
    }
}

impl Http for JniHttp<'_, '_> {
    fn post(&self, url: &str, content_type: &str, body: &[u8]) -> Result<Vec<u8>, String> {
        let result = {
            let mut env = self.env.borrow_mut();
            let url = env.new_string(url).map_err(|e| e.to_string())?;
            let kind = env.new_string(content_type).map_err(|e| e.to_string())?;
            let body = env.byte_array_from_slice(body).map_err(|e| e.to_string())?;
            env.call_static_method(
                "com/lumevo/labelstudio/core/Net",
                "post",
                "(Ljava/lang/String;Ljava/lang/String;[B)[B",
                &[JValue::Object(&url), JValue::Object(&kind), JValue::Object(&body)],
            )
        };
        self.bytes(result)
    }

    fn get(&self, url: &str) -> Result<Vec<u8>, String> {
        let result = {
            let mut env = self.env.borrow_mut();
            let url = env.new_string(url).map_err(|e| e.to_string())?;
            env.call_static_method("com/lumevo/labelstudio/core/Net", "get", "(Ljava/lang/String;)[B", &[JValue::Object(&url)])
        };
        self.bytes(result)
    }
}

fn status(cloud: &Cloud) -> Value {
    json!({
        "signed_in": cloud.signed_in(), "email": cloud.email(), "last_sync": cloud.last_sync(),
        // The server in use, whether it is a self-hosted one, and the build's own (empty in
        // the community edition: it asks for a server).
        "server": cloud.service(), "custom_server": cloud.custom_server(),
        "default_server": label_studio::sync::default_service(),
        "cloud_server": label_studio::sync::CLOUD_SERVICE,
        "keep_new_here": cloud.keeps_new_here(),
    })
}

fn print_job(job: &relay::Claimed) -> Result<Value, String> {
    let selected = relay::selection(&job.options)?;
    let project = std::str::from_utf8(&job.project).map_err(|_| "Invalid remote label text")?;
    Ok(json!({
        "project": project, "pages": selected.pages,
        "copies": selected.copies, "alignment": selected.alignment,
        "printer": job.printer, "name": job.name, "from": job.from,
    }))
}

/// Every account call, with the platform's network (Android's through JNI, iOS's through
/// a callback, see ffi.rs).
pub(crate) fn dispatch(http: &dyn Http, method: &str, args: &Value) -> Result<Value, String> {
    use label_studio::fontlib;
    // The server in use, without waiting for a sync that holds the account.
    let server = || DIR.lock().unwrap_or_else(|e| e.into_inner()).clone().map(|d| Cloud::open(d).service().to_string()).unwrap_or_default();
    // The font library needs the network but not the account.
    match method {
        // A newer signed release with an APK for this phone, or null.
        "update_check" => return update_check(http, args["version"].as_str().unwrap_or("0"), args["abis"].as_array()),
        // A network printer's own status (Zebra ~HS, TSPL <ESC>!?): {"ready", "text"}. Blocks
        // for up to about three seconds, so it runs here, beside the engine's queue.
        "printer_status" => {
            use label_studio::print::{lang::Language, status};
            let language = match args["language"].as_str().unwrap_or_default() {
                "zpl" => Language::Zpl,
                "tspl" => Language::Tspl,
                other => return Err(format!("No status query for {other} printers")),
            };
            let address = args["address"].as_str().unwrap_or_default();
            let s = status::ask(&format!("tcp://{address}"), language)?;
            return Ok(json!({ "ready": s.ready(), "text": s.text() }));
        }
        "font_library" => {
            return serde_json::to_value(fontlib::catalogue(http, &server())?).map_err(|e| e.to_string());
        }
        "font_install" => {
            let family = args.get("family").and_then(Value::as_str).unwrap_or("");
            let font = fontlib::catalogue(http, &server())?.into_iter().find(|f| f.family == family).ok_or("That font is not in the library")?;
            fontlib::install(http, &font)?;
            return Ok(Value::Null);
        }
        _ => {}
    }
    // ---------------- calls that do not wait for a running sync ----------------
    let arg = |key: &str| args.get(key).and_then(Value::as_str).unwrap_or("").to_string();
    match method {
        "printer_key" => return Ok(json!(printer_key(&arg("address")))),
        // ---- the local network (sync::lan): straight to the account's devices here ----
        // Sends to another device when it is on this network; {"sent": false} means use the
        // cloud. Blocks until printed (call from a background thread).
        "lan_send" => {
            relay::selection(&args["options"])?;
            let dir = DIR.lock().unwrap_or_else(|e| e.into_inner()).clone().ok_or("Engine not started")?;
            let own = Cloud::open(dir);
            let Some((_, key)) = own.lan_identity() else { return Ok(json!({ "sent": false })) };
            return Ok(match label_studio::sync::lan::send(
                &arg("host"),
                &key,
                &arg("from"),
                &arg("printer"),
                &arg("name"),
                args.get("labels").and_then(Value::as_u64).unwrap_or(1) as u32,
                &args["options"],
                arg("project").as_bytes(),
            ) {
                label_studio::sync::lan::Sent::Done(Ok(m)) => json!({ "sent": true, "ok": true, "message": m }),
                label_studio::sync::lan::Sent::Done(Err(m)) => json!({ "sent": true, "ok": false, "message": m }),
                label_studio::sync::lan::Sent::NotHere => json!({ "sent": false }),
            });
        }
        // Listen for the account's devices on this network while sharing (`on`), or stop.
        "lan_host" => {
            label_studio::sync::lan::watch();
            let dir = DIR.lock().unwrap_or_else(|e| e.into_inner()).clone().ok_or("Engine not started")?;
            let identity = if args["on"].as_bool().unwrap_or(false) { Cloud::open(dir).lan_identity() } else { None };
            let mut lan = LAN.lock().unwrap_or_else(|e| e.into_inner());
            match identity {
                Some((device, key)) if lan.host.as_ref().map(|(_, k)| k) != Some(&key) => {
                    let (host, jobs) = label_studio::sync::lan::host(&device, &key)?;
                    lan.host = Some((host, key));
                    std::thread::spawn(move || {
                        for job in jobs {
                            let mut lan = LAN.lock().unwrap_or_else(|e| e.into_inner());
                            let id = lan.next;
                            lan.next += 1;
                            lan.waiting.push_back((id, job));
                        }
                    });
                }
                Some(_) => {}
                None => lan.host = None,
            }
            return Ok(json!({ "listening": lan.host.is_some() }));
        }
        // The next job from the network, in the form of `relay_claim`, or null.
        "lan_take" => {
            let mut lan = LAN.lock().unwrap_or_else(|e| e.into_inner());
            let Some((id, job)) = lan.waiting.pop_front() else { return Ok(Value::Null) };
            let mut reply = match print_job(&job.job) {
                Ok(reply) => reply,
                Err(message) => {
                    job.finish(false, &message);
                    return Err(message);
                }
            };
            reply["lan"] = json!(id);
            lan.printing.push((id, job));
            return Ok(reply);
        }
        "lan_finish" => {
            let id = args.get("lan").and_then(Value::as_u64).unwrap_or(0);
            let job = {
                let mut lan = LAN.lock().unwrap_or_else(|e| e.into_inner());
                lan.printing.iter().position(|(i, _)| *i == id).map(|at| lan.printing.remove(at).1)
            };
            if let Some(job) = job {
                job.finish(args["ok"].as_bool().unwrap_or(false), &arg("message"));
            }
            return Ok(Value::Null);
        }
        // Before each print: may this phone print on the plan? (Also logs the print.)
        "check_print" => {
            let dir = DIR.lock().unwrap_or_else(|e| e.into_inner()).clone().ok_or("Engine not started")?;
            let mut own = Cloud::open(dir);
            let via = arg("via");
            let check = own.check_print(
                http,
                &printer_key(&arg("address")),
                &arg("name"),
                &arg("kind"),
                &arg("label"),
                args.get("labels").and_then(Value::as_u64).unwrap_or(1),
                args.get("copies").and_then(Value::as_u64).unwrap_or(1) as u32,
                (!via.is_empty()).then_some(via.as_str()),
            );
            return Ok(match check {
                PrintCheck::Allowed => json!({ "ok": true }),
                PrintCheck::StationLimit { used, limit } => json!({ "ok": false, "used": used, "limit": limit }),
                PrintCheck::Removed { until } => json!({ "ok": false, "removed": true, "until": until }),
            });
        }
        // The Android caller delivers requests away from both engine locks.
        "usage" | "usage_event" | "usage_consent" | "feedback_send" | "feedback_later" | "feedback_done" => {
            let dir = DIR.lock().unwrap_or_else(|e| e.into_inner()).clone().ok_or("Engine not started")?;
            let mut t = label_studio::telemetry::Telemetry::load_in(&dir);
            let official = args["official"].as_bool().unwrap_or(false);
            let arg = |key: &str| args[key].as_str().unwrap_or("");
            match method {
                "usage_event" => {
                    if arg("name") == "printed" {
                        t.prints += 1;
                        t.save();
                    }
                    let client = label_studio::analytics::Client { official, platform: "android", email: arg("account") };
                    let event = client.event(&t, arg("name"), arg("detail"), args["count"].as_u64().unwrap_or(0));
                    return Ok(event.and_then(label_studio::analytics::requests).unwrap_or(Value::Null));
                }
                "usage_consent" => t.set_sharing(official, args["on"].as_bool().unwrap_or(false)),
                "feedback_later" => t.feedback_later(),
                "feedback_done" => t.feedback_finished(),
                "feedback_send" => {
                    let site = {
                        let guard = CLOUD.lock().unwrap_or_else(|e| e.into_inner());
                        label_studio::sync::site_url(guard.as_ref().ok_or("Engine not started")?.service())
                    };
                    label_studio::telemetry::send_feedback(http, &site, &t.install_id, arg("edition"), arg("better"), arg("wanted"), arg("email"))?;
                    t.feedback_finished();
                }
                _ => {}
            }
            t.save();
            return Ok(json!({
                "consent": if official { t.consent } else { t.community_analytics },
                "sharing": t.sharing(official),
                "feedbackDue": t.feedback_due(),
            }));
        }
        _ => {}
    }
    let mut guard = CLOUD.lock().unwrap_or_else(|e| e.into_inner());
    let cloud = guard.as_mut().ok_or("Engine not started")?;
    let text = |key: &str| args.get(key).and_then(Value::as_str).unwrap_or("");
    match method {
        "status" => {
            // New labels are shared with a team from the start, also before the first sync.
            if let Some(e) = ENGINE.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                e.library.share_new = cloud.shares_new();
            }
            Ok(status(cloud))
        }
        // New labels stay on this phone (`on`), or sync like the others.
        "keep_new_here" => {
            cloud.keep_new_here(args["on"].as_bool().unwrap_or(false))?;
            if let Some(e) = ENGINE.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                e.library.share_new = cloud.shares_new();
            }
            Ok(status(cloud))
        }
        "sign_in" | "sign_up" => {
            cloud.sign_up_as(http, text("email"), text("password"), text("device"), method == "sign_up", text("name"), text("company"))?;
            Ok(status(cloud))
        }
        "sign_out" => {
            cloud.sign_out(http)?;
            Ok(status(cloud))
        }
        // The server: LL Studio Cloud (the build's default, "") or a self-hosted one.
        "set_server" => {
            cloud.set_server(text("server"))?;
            Ok(status(cloud))
        }
        "change_password" => {
            cloud.change_password(http, text("current"), text("password"))?;
            Ok(status(cloud))
        }
        "request_reset" => {
            cloud.request_reset(http, text("email"))?;
            Ok(status(cloud))
        }
        "reset_password" => {
            cloud.reset_password(http, text("email"), text("code"), text("password"), text("device"))?;
            Ok(status(cloud))
        }
        // A session made in the browser (single sign-on), and calls that need no account.
        "adopt_session" => {
            cloud.adopt_session(text("token"), text("email"))?;
            Ok(status(cloud))
        }
        "call_public" => {
            let kind = text("kind").to_string();
            if !matches!(kind.as_str(), "query" | "mutation" | "action") {
                return Err("bad kind".into());
            }
            let path = text("path").to_string();
            cloud.call_public(http, &kind, &path, args.get("args").cloned().unwrap_or(json!({})))
        }
        "delete_account" => {
            cloud.delete_account(http)?;
            Ok(status(cloud))
        }
        "summary" => {
            cloud.summary(http)
        }
        // ---------------- plan, team, billing, print log (sync::account) ----------------
        "plan" => Ok(plan_json(&cloud.plan(), cloud.plan_details())),
        "plan_refresh" => {
            let _ = cloud.refresh_plan(http)?;
            Ok(plan_json(&cloud.plan(), cloud.plan_details()))
        }
        "release_station" => {
            cloud.release_station(http, text("key"))?;
            let _ = cloud.refresh_plan(http);
            Ok(plan_json(&cloud.plan(), cloud.plan_details()))
        }
        "team" => {
            cloud.team(http)
        }
        "team_change" => {
            let what = text("what").to_string();
            cloud.team_change(http, &what, args.get("args").cloned().unwrap_or(json!({})))
        }
        // Any function of the service as this account ({kind, path, args}); editions of the
        // app use it for what this core has no call for.
        "call" => {
            let kind = text("kind").to_string();
            if !matches!(kind.as_str(), "query" | "mutation" | "action") {
                return Err("bad kind".into());
            }
            let path = text("path").to_string();
            cloud.call_authed(http, &kind, &path, args.get("args").cloned().unwrap_or(json!({})))
        }
        // ---------------- printing through another device (sync::relay) ----------------
        "relay_printers" => {
            let devices = cloud.relay_printers(http)?;
            Ok(Value::Array(
                devices
                    .into_iter()
                    .map(|d| {
                        let printers: Vec<Value> = d.printers.iter().map(|p| json!({ "id": p.id, "name": p.name, "kind": p.kind, "dpi": p.dpi })).collect();
                        json!({ "host": d.host, "device": d.device, "platform": d.platform, "online": d.online, "seen": d.seen, "printers": printers })
                    })
                    .collect(),
            ))
        }
        "relay_publish" => {
            let printers: Vec<relay::Shared> = args["printers"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| relay::Shared {
                    id: p["id"].as_str().unwrap_or("").into(),
                    name: p["name"].as_str().unwrap_or("Printer").into(),
                    kind: p["kind"].as_str().unwrap_or("").into(),
                    dpi: p["dpi"].as_f64().unwrap_or(203.) as u32,
                })
                .collect();
            let (jobs, busy) = cloud.relay_publish(http, "android", &printers)?;
            let jobs: Vec<Value> = jobs.iter().map(|j| json!({ "id": j.id, "printer": j.printer, "name": j.name, "from": j.from, "labels": j.labels })).collect();
            Ok(json!({ "jobs": jobs, "busy": busy, "every_ms": relay::check_in_every(busy).as_millis() as u64 }))
        }
        "relay_send" => {
            let (id, online) = cloud.relay_send(
                http,
                text("host"),
                text("printer"),
                text("project").as_bytes(),
                text("name"),
                args["labels"].as_f64().unwrap_or(1.) as u32,
                &args["options"],
            )?;
            Ok(json!({ "id": id, "online": online }))
        }
        "relay_claim" => {
            let id = text("id");
            let Some(job) = cloud.relay_claim(http, id)? else { return Ok(Value::Null) };
            let result = print_job(&job);
            if let Err(message) = &result {
                let _ = cloud.relay_finish(http, id, false, message);
            }
            result
        }
        "relay_finish" => {
            cloud.relay_finish(http, text("id"), args["ok"].as_bool().unwrap_or(false), text("message"))?;
            Ok(Value::Null)
        }
        "relay_cancel" => {
            cloud.relay_cancel(http, text("id"))?;
            Ok(Value::Null)
        }
        "relay_status" => {
            Ok(match cloud.relay_status(http, text("id"))? {
                Some(s) => json!({ "state": s.state, "message": s.message, "online": s.online, "finished": s.finished() }),
                None => Value::Null,
            })
        }
        "sync" | "sync_label" | "receive_changes" => {
            let engine = |f: &mut dyn FnMut(&mut crate::engine::Engine)| -> Result<(), String> {
                let mut guard = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
                f(guard.as_mut().ok_or("Engine not started")?);
                Ok(())
            };
            let unchanged = json!({ "sent": 0, "received": 0, "last_sync": cloud.last_sync() });
            let mut current = Ok(());
            engine(&mut |e| current = e.library.check_current())?;
            current?;
            let exchange = if method == "receive_changes" {
                let Some(delta) = cloud.receive_changes(http)? else {
                    return Ok(unchanged);
                };
                delta
            } else {
                let mut outgoing = Vec::new();
                engine(&mut |e| {
                    outgoing = if method == "sync_label" {
                        cloud.saved_label(&e.library, text("id"))
                    } else {
                        cloud.outgoing(&e.library)
                    };
                })?;
                if method == "sync_label" && outgoing.is_empty() {
                    return Ok(unchanged);
                }
                cloud.exchange(http, outgoing)?
            };
            let mut report = None;
            let mut exchange = Some(exchange);
            engine(&mut |e| {
                if let Some(x) = exchange.take() {
                    let font = e.font.clone();
                    report = Some(cloud.apply(&mut e.library, &font, x));
                }
            })?;
            let report = report.ok_or("Sync did not finish")?;
            Ok(json!({ "sent": report.sent, "received": report.received, "changed": report.changed, "updatedLabels": report.updated_labels, "problems": report.problems, "teamChanged": report.team_changed, "last_sync": cloud.last_sync() }))
        }
        "put" => cloud.put(text("kind"), text("id"), &args["body"]).map(|changed| json!(changed)),
        "remove" => cloud.remove(text("kind"), text("id")).map(|_| Value::Null),
        "get" => Ok(cloud.get(text("kind"), text("id")).unwrap_or(Value::Null)),
        "list" => Ok(Value::Array(cloud.list(text("kind")).into_iter().map(|(id, body)| json!({ "id": id, "body": body })).collect())),
        _ => Err(format!("Unknown cloud call “{method}”")),
    }
}

/// Reads this build's release manifest (signature checked) and picks the APK for the first
/// of the phone's ABIs that has one (else the universal APK).
fn update_check(http: &dyn Http, current: &str, abis: Option<&Vec<Value>>) -> Result<Value, String> {
    use label_studio::update;
    let Some((url, key)) = update::configured() else { return Ok(Value::Null) };
    let manifest = http.get(&url)?;
    let sig = http.get(&format!("{url}.sig"))?;
    let release = update::verify(&manifest, &String::from_utf8_lossy(&sig), &key)?;
    if !update::newer(current, &release.version) {
        return Ok(Value::Null);
    }
    let names = abis.into_iter().flatten().filter_map(Value::as_str).map(|a| format!("android-{a}")).chain(["android-universal".to_string()]);
    for platform in names {
        if let Some(f) = release.files_for(&platform).first() {
            return Ok(json!({ "version": release.version, "notes": release.notes, "name": f.name, "url": f.url, "sha256": f.sha256, "size": f.size }));
        }
    }
    Ok(Value::Null)
}

#[no_mangle]
pub extern "system" fn Java_com_lumevo_labelstudio_core_Core_cloud<'l>(mut env: JNIEnv<'l>, _class: JClass<'l>, method: JString<'l>, args: JString<'l>) -> jstring {
    let method: String = env.get_string(&method).map(Into::into).unwrap_or_default();
    let args: String = env.get_string(&args).map(Into::into).unwrap_or_default();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let args: Value = serde_json::from_str(&args).map_err(|e| format!("Bad JSON: {e}"))?;
        let http = JniHttp { env: RefCell::new(&mut env) };
        dispatch(&http, &method, &args)
    }))
    .unwrap_or_else(|_| Err("Internal error".into()));
    match result {
        Ok(value) => env.new_string(value.to_string()).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut()),
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalStateException", message);
            std::ptr::null_mut()
        }
    }
}
