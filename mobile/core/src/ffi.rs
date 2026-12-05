//! C interface for the iOS app (and any non-Android host): the same engine and account
//! calls as the JNI layer, as JSON in and JSON out.
//!
//!   ll_start(files, cache, fonts)        -> null, or an error message
//!   ll_engine(method, args_json)         -> {"ok": value} or {"error": "..."}
//!   ll_cloud(method, args_json)          -> the same, for account calls (cloud.rs)
//!   ll_set_http(context, post, get)      the host's network, used by account calls
//!   ll_free(string)                      every returned string is freed with this
//!
//! Bytes (rendered pages, print jobs) travel base64-encoded inside the JSON.
use crate::{cloud, engine::Engine, ENGINE};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use label_studio::sync::Http;
use serde_json::{json, Value};
use std::ffi::{c_char, c_void, CStr, CString};
use std::path::PathBuf;
use std::sync::Mutex;

/// The host's HTTP functions: they return a malloc'd buffer through `out`/`out_len`
/// (freed with `free_fn`), and 0 on success or non-zero with an error message in `out`.
pub type PostFn = extern "C" fn(ctx: *mut c_void, url: *const c_char, content_type: *const c_char, body: *const u8, body_len: usize, out: *mut *mut u8, out_len: *mut usize) -> i32;
pub type GetFn = extern "C" fn(ctx: *mut c_void, url: *const c_char, out: *mut *mut u8, out_len: *mut usize) -> i32;
pub type FreeFn = extern "C" fn(ptr: *mut u8);

#[derive(Clone, Copy)]
struct HostHttp {
    ctx: usize,
    post: PostFn,
    get: GetFn,
    free: FreeFn,
}

static HTTP: Mutex<Option<HostHttp>> = Mutex::new(None);

impl HostHttp {
    fn take(&self, status: i32, out: *mut u8, len: usize) -> Result<Vec<u8>, String> {
        let bytes = if out.is_null() { Vec::new() } else { unsafe { std::slice::from_raw_parts(out, len) }.to_vec() };
        if !out.is_null() {
            (self.free)(out);
        }
        if status == 0 {
            Ok(bytes)
        } else {
            Err(String::from_utf8_lossy(&bytes).into_owned())
        }
    }
}

impl Http for HostHttp {
    fn post(&self, url: &str, content_type: &str, body: &[u8]) -> Result<Vec<u8>, String> {
        let (url, kind) = (cstring(url)?, cstring(content_type)?);
        let (mut out, mut len) = (std::ptr::null_mut(), 0usize);
        let status = (self.post)(self.ctx as *mut c_void, url.as_ptr(), kind.as_ptr(), body.as_ptr(), body.len(), &mut out, &mut len);
        self.take(status, out, len)
    }
    fn get(&self, url: &str) -> Result<Vec<u8>, String> {
        let url = cstring(url)?;
        let (mut out, mut len) = (std::ptr::null_mut(), 0usize);
        let status = (self.get)(self.ctx as *mut c_void, url.as_ptr(), &mut out, &mut len);
        self.take(status, out, len)
    }
}

fn cstring(s: &str) -> Result<CString, String> {
    CString::new(s).map_err(|_| "A text contains a NUL character".to_string())
}

fn read(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

fn give(s: String) -> *mut c_char {
    CString::new(s.replace('\0', "")).map(CString::into_raw).unwrap_or(std::ptr::null_mut())
}

fn answer(result: Result<Value, String>) -> *mut c_char {
    give(match result {
        Ok(v) => json!({ "ok": v }).to_string(),
        Err(e) => json!({ "error": e }).to_string(),
    })
}

/// Runs `f`, turning panics into an error answer.
fn guarded(f: impl FnOnce() -> Result<Value, String>) -> Result<Value, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|p| {
        Err(p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_else(|| "Internal error".into()))
    })
}

/// Starts the engine. Returns null, or an error message (free it with `ll_free`).
#[no_mangle]
pub extern "C" fn ll_start(files: *const c_char, cache: *const c_char, fonts: *const c_char) -> *mut c_char {
    let (files, cache, fonts) = (read(files), read(cache), read(fonts));
    let started = std::panic::catch_unwind(|| {
        let fonts = (!fonts.is_empty()).then(|| PathBuf::from(&fonts));
        Engine::new(&PathBuf::from(&files), &PathBuf::from(&cache), fonts.as_deref())
    })
    .unwrap_or_else(|_| Err("Engine failed to start".into()));
    match started {
        Ok(engine) => {
            *ENGINE.lock().unwrap_or_else(|e| e.into_inner()) = Some(engine);
            cloud::start(&PathBuf::from(&files));
            std::ptr::null_mut()
        }
        Err(e) => give(e),
    }
}

#[no_mangle]
pub extern "C" fn ll_set_http(ctx: *mut c_void, post: PostFn, get: GetFn, free: FreeFn) {
    *HTTP.lock().unwrap_or_else(|e| e.into_inner()) = Some(HostHttp { ctx: ctx as usize, post, get, free });
}

#[no_mangle]
pub extern "C" fn ll_free(s: *mut c_char) {
    if !s.is_null() {
        drop(unsafe { CString::from_raw(s) });
    }
}

fn s(args: &Value, key: &str) -> String {
    args[key].as_str().unwrap_or("").to_string()
}

fn index(args: &Value) -> usize {
    args["index"].as_u64().unwrap_or(0) as usize
}

/// One engine call; the methods of the JNI layer, plus `call` for the newer JSON API.
pub fn engine_call(engine: &mut Engine, method: &str, args: &Value) -> Result<Value, String> {
    Ok(match method {
        "list" => engine.list(&s(args, "query")),
        "import" => json!(engine.import(&PathBuf::from(s(args, "path")))?),
        "rename" => json!(engine.rename(&s(args, "id"), &s(args, "name"), &s(args, "tag")).is_ok()),
        "duplicate_template" => json!(engine.duplicate_template(&s(args, "id"))?),
        "delete_template" => json!(engine.delete_template(&s(args, "id")).is_ok()),
        "open" => engine.open(&s(args, "id"))?,
        "create" => engine.create(args["width"].as_f64().unwrap_or(50.) as f32, args["height"].as_f64().unwrap_or(30.) as f32, &s(args, "name"))?,
        "info" => engine.info()?,
        "render" => {
            let (w, h, rgba) = engine.render(index(args).min(10_000), args["dpi"].as_f64().unwrap_or(203.) as f32)?;
            json!({ "width": w, "height": h, "rgba": B64.encode(rgba) })
        }
        "update" => json!(engine.update(index(args), &args["patch"]).is_ok()),
        "update_label" => json!(engine.update_label(&args["patch"]).is_ok()),
        "add" => json!(engine.add(&s(args, "kind"))?),
        "add_image" => json!(engine.add_image(&PathBuf::from(s(args, "path")), &s(args, "name"))?),
        "remove" => json!(engine.remove(index(args)).is_ok()),
        "duplicate" => json!(engine.duplicate(index(args))?),
        "arrange" => json!(engine.arrange(index(args), args["front"].as_bool().unwrap_or(true))?),
        "undo" => json!(engine.undo()),
        "redo" => json!(engine.redo()),
        "save" => json!(engine.save()?),
        "import_data" => json!(engine.import_data(&PathBuf::from(s(args, "path")))?),
        "clear_data" => json!(engine.clear_data().is_ok()),
        "encode" => json!({ "job": B64.encode(engine.encode(&args["options"])?) }),
        "barcode_formats" => Engine::barcode_formats(),
        "fonts" => Engine::fonts(),
        "call" => engine.call(&s(args, "method"), &args["args"])?,
        other => return Err(format!("Unknown engine call “{other}”")),
    })
}

#[no_mangle]
pub extern "C" fn ll_engine(method: *const c_char, args: *const c_char) -> *mut c_char {
    let (method, args) = (read(method), read(args));
    answer(guarded(|| {
        let args: Value = if args.is_empty() { json!({}) } else { serde_json::from_str(&args).map_err(|e| format!("Bad JSON: {e}"))? };
        let mut guard = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        let engine = guard.as_mut().ok_or("Engine not started")?;
        engine_call(engine, &method, &args)
    }))
}

#[no_mangle]
pub extern "C" fn ll_cloud(method: *const c_char, args: *const c_char) -> *mut c_char {
    let (method, args) = (read(method), read(args));
    answer(guarded(|| {
        let args: Value = if args.is_empty() { json!({}) } else { serde_json::from_str(&args).map_err(|e| format!("Bad JSON: {e}"))? };
        let http = HTTP.lock().unwrap_or_else(|e| e.into_inner()).ok_or("The app has not set up its network")?;
        cloud::dispatch(&http, &method, &args)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(f: extern "C" fn(*const c_char, *const c_char) -> *mut c_char, method: &str, args: Value) -> Value {
        let (m, a) = (CString::new(method).unwrap(), CString::new(args.to_string()).unwrap());
        let out = f(m.as_ptr(), a.as_ptr());
        let text = read(out);
        ll_free(out);
        serde_json::from_str(&text).unwrap()
    }

    /// The whole path an iOS app takes: start, make a label, render it, encode a job.
    #[test]
    fn the_c_interface_makes_renders_and_encodes_a_label() {
        let dir = std::env::temp_dir().join(format!("ll-ffi-{}", std::process::id()));
        let (files, cache) = (dir.join("files"), dir.join("cache"));
        std::fs::create_dir_all(&files).unwrap();
        std::fs::create_dir_all(&cache).unwrap();
        let (f, c, n) = (CString::new(files.to_string_lossy().as_ref()).unwrap(), CString::new(cache.to_string_lossy().as_ref()).unwrap(), CString::new("").unwrap());
        let started = ll_start(f.as_ptr(), c.as_ptr(), n.as_ptr());
        assert!(started.is_null(), "{}", read(started));
        let made = call(ll_engine, "create", json!({ "width": 50, "height": 30, "name": "Shelf" }));
        assert!(made["ok"].is_object(), "{made}");
        let page = call(ll_engine, "render", json!({ "index": 0, "dpi": 203 }));
        let (w, h) = (page["ok"]["width"].as_u64().unwrap(), page["ok"]["height"].as_u64().unwrap());
        assert_eq!(B64.decode(page["ok"]["rgba"].as_str().unwrap()).unwrap().len() as u64, w * h * 4);
        let job = call(ll_engine, "encode", json!({ "options": { "pages": [0], "copies": 1, "dpi": 203 } }));
        let bytes = B64.decode(job["ok"]["job"].as_str().expect("a print job")).unwrap();
        assert!(bytes.len() > 100, "{job}");
        let unknown = call(ll_engine, "nope", json!({}));
        assert!(unknown["error"].as_str().unwrap().contains("nope"));
        // Account calls without a network set up say so instead of crashing.
        let cloud = call(ll_cloud, "status", json!({}));
        assert!(cloud["error"].is_string() || cloud["ok"].is_object());
        let _ = std::fs::remove_dir_all(dir);
    }
}
