//! The phone engine: JNI bindings for Android (`com.lumevo.labelstudio.core.Core`, below)
//! and a C interface for iOS (`ffi`). Structured values cross as
//! JSON strings, images and print jobs as byte arrays. Errors and panics become a
//! Java `IllegalStateException` with a readable message.
pub mod api;
pub mod cloud;
pub mod engine;
pub mod ffi;

use engine::Engine;
use jni::{
    objects::{JClass, JString},
    sys::{jboolean, jbyteArray, jint, jstring, JNI_FALSE, JNI_TRUE},
    JNIEnv,
};
use std::{path::PathBuf, sync::Mutex};

pub(crate) static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);

fn text(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(Into::into).unwrap_or_default()
}

/// Runs `f` with the engine, turning errors and panics into Java exceptions.
fn with<'l, T: Default>(
    env: &mut JNIEnv<'l>,
    f: impl FnOnce(&mut Engine, &mut JNIEnv<'l>) -> Result<T, String>,
) -> T {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut guard = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        match guard.as_mut() {
            Some(engine) => f(engine, env),
            None => Err("Engine not started".into()),
        }
    }))
    .unwrap_or_else(|p| {
        Err(p
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| p.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "Internal error".into()))
    });
    match result {
        Ok(v) => v,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalStateException", message);
            T::default()
        }
    }
}

fn jstr(env: &mut JNIEnv, s: String) -> Result<jstring, String> {
    env.new_string(s).map(|s| s.into_raw()).map_err(|e| e.to_string())
}

fn jbytes(env: &mut JNIEnv, b: &[u8]) -> Result<jbyteArray, String> {
    env.byte_array_from_slice(b).map(|a| a.into_raw()).map_err(|e| e.to_string())
}

fn json_arg(env: &mut JNIEnv, s: &JString) -> Result<serde_json::Value, String> {
    serde_json::from_str(&text(env, s)).map_err(|e| format!("Bad JSON: {e}"))
}

/// Declares `Java_com_lumevo_labelstudio_core_Core_<name>` running `$body` with the
/// engine (`engine`) and JNI environment (`env`) in scope.
macro_rules! jni_fn {
    ($name:ident ( $($arg:ident : $ty:ty),* ) -> $ret:ty, |$engine:ident, $env:ident| $body:block) => {
        #[no_mangle]
        pub extern "system" fn $name<'l>(mut env: JNIEnv<'l>, _class: JClass<'l>, $($arg: $ty),*) -> $ret {
            with(&mut env, |$engine: &mut Engine, $env: &mut JNIEnv<'l>| -> Result<$ret, String> { $body })
        }
    };
}

/// Starts the engine. Returns null, or an error message to show.
#[no_mangle]
pub extern "system" fn Java_com_lumevo_labelstudio_core_Core_start<'l>(
    mut env: JNIEnv<'l>,
    _class: JClass<'l>,
    files: JString<'l>,
    cache: JString<'l>,
    fonts: JString<'l>,
) -> jstring {
    let (files, cache, fonts) = (text(&mut env, &files), text(&mut env, &cache), text(&mut env, &fonts));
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
        Err(e) => env.new_string(e).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut()),
    }
}

jni_fn!(Java_com_lumevo_labelstudio_core_Core_list(query: JString<'l>) -> jstring, |engine, env| {
    let q = text(env, &query);
    jstr(env, engine.list(&q).to_string())
});

jni_fn!(Java_com_lumevo_labelstudio_core_Core_importFile(path: JString<'l>) -> jstring, |engine, env| {
    let p = text(env, &path);
    let id = engine.import(&PathBuf::from(p))?;
    jstr(env, id)
});

jni_fn!(Java_com_lumevo_labelstudio_core_Core_rename(id: JString<'l>, name: JString<'l>, tag: JString<'l>) -> jboolean, |engine, env| {
    let (id, name, tag) = (text(env, &id), text(env, &name), text(env, &tag));
    engine.rename(&id, &name, &tag).map(|_| JNI_TRUE)
});

jni_fn!(Java_com_lumevo_labelstudio_core_Core_duplicateTemplate(id: JString<'l>) -> jstring, |engine, env| {
    let id = text(env, &id);
    let new = engine.duplicate_template(&id)?;
    jstr(env, new)
});

jni_fn!(Java_com_lumevo_labelstudio_core_Core_deleteTemplate(id: JString<'l>) -> jboolean, |engine, env| {
    let id = text(env, &id);
    engine.delete_template(&id).map(|_| JNI_TRUE)
});

jni_fn!(Java_com_lumevo_labelstudio_core_Core_open(id: JString<'l>) -> jstring, |engine, env| {
    let id = text(env, &id);
    let info = engine.open(&id)?;
    jstr(env, info.to_string())
});

jni_fn!(Java_com_lumevo_labelstudio_core_Core_create(width: f32, height: f32, name: JString<'l>) -> jstring, |engine, env| {
    let name = text(env, &name);
    let info = engine.create(width, height, &name)?;
    jstr(env, info.to_string())
});

jni_fn!(Java_com_lumevo_labelstudio_core_Core_info() -> jstring, |engine, env| {
    let info = engine.info()?;
    jstr(env, info.to_string())
});

// Width and height (big-endian u32 each) followed by RGBA pixels.
jni_fn!(Java_com_lumevo_labelstudio_core_Core_render(page: jint, dpi: f32) -> jbyteArray, |engine, env| {
    let (w, h, rgba) = engine.render(page.max(0) as usize, dpi)?;
    let mut out = Vec::with_capacity(8 + rgba.len());
    out.extend(w.to_be_bytes());
    out.extend(h.to_be_bytes());
    out.extend(rgba);
    jbytes(env, &out)
});

jni_fn!(Java_com_lumevo_labelstudio_core_Core_update(index: jint, patch: JString<'l>) -> jboolean, |engine, env| {
    let patch = json_arg(env, &patch)?;
    engine.update(index.max(0) as usize, &patch).map(|_| JNI_TRUE)
});

jni_fn!(Java_com_lumevo_labelstudio_core_Core_updateLabel(patch: JString<'l>) -> jboolean, |engine, env| {
    let patch = json_arg(env, &patch)?;
    engine.update_label(&patch).map(|_| JNI_TRUE)
});

jni_fn!(Java_com_lumevo_labelstudio_core_Core_add(kind: JString<'l>) -> jint, |engine, env| {
    let kind = text(env, &kind);
    engine.add(&kind).map(|i| i as jint)
});

jni_fn!(Java_com_lumevo_labelstudio_core_Core_addImage(path: JString<'l>, name: JString<'l>) -> jint, |engine, env| {
    let (path, name) = (text(env, &path), text(env, &name));
    engine.add_image(&PathBuf::from(path), &name).map(|i| i as jint)
});

jni_fn!(Java_com_lumevo_labelstudio_core_Core_remove(index: jint) -> jboolean, |engine, _env| {
    engine.remove(index.max(0) as usize).map(|_| JNI_TRUE)
});

jni_fn!(Java_com_lumevo_labelstudio_core_Core_duplicate(index: jint) -> jint, |engine, _env| {
    engine.duplicate(index.max(0) as usize).map(|i| i as jint)
});

jni_fn!(Java_com_lumevo_labelstudio_core_Core_arrange(index: jint, front: jboolean) -> jint, |engine, _env| {
    engine.arrange(index.max(0) as usize, front != JNI_FALSE).map(|i| i as jint)
});

jni_fn!(Java_com_lumevo_labelstudio_core_Core_undo() -> jboolean, |engine, _env| {
    Ok(if engine.undo() { JNI_TRUE } else { JNI_FALSE })
});

jni_fn!(Java_com_lumevo_labelstudio_core_Core_redo() -> jboolean, |engine, _env| {
    Ok(if engine.redo() { JNI_TRUE } else { JNI_FALSE })
});

jni_fn!(Java_com_lumevo_labelstudio_core_Core_save() -> jstring, |engine, env| {
    let id = engine.save()?;
    jstr(env, id)
});

jni_fn!(Java_com_lumevo_labelstudio_core_Core_importData(path: JString<'l>) -> jint, |engine, env| {
    let p = text(env, &path);
    engine.import_data(&PathBuf::from(p)).map(|n| n as jint)
});

jni_fn!(Java_com_lumevo_labelstudio_core_Core_clearData() -> jboolean, |engine, _env| {
    engine.clear_data().map(|_| JNI_TRUE)
});

jni_fn!(Java_com_lumevo_labelstudio_core_Core_encode(options: JString<'l>) -> jbyteArray, |engine, env| {
    let opts = json_arg(env, &options)?;
    let job = engine.encode(&opts)?;
    jbytes(env, &job)
});

jni_fn!(Java_com_lumevo_labelstudio_core_Core_barcodeFormats() -> jstring, |_engine, env| {
    jstr(env, Engine::barcode_formats().to_string())
});

jni_fn!(Java_com_lumevo_labelstudio_core_Core_fonts() -> jstring, |_engine, env| {
    jstr(env, Engine::fonts().to_string())
});

// Every newer engine feature: a method name with JSON arguments, a JSON result.
jni_fn!(Java_com_lumevo_labelstudio_core_Core_call(method: JString<'l>, args: JString<'l>) -> jstring, |engine, env| {
    let method = text(env, &method);
    let args = json_arg(env, &args)?;
    let result = engine.call(&method, &args)?;
    jstr(env, result.to_string())
});
