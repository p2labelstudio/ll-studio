//! The font library: open-licence fonts kept on the sync service, downloaded when the
//! user adds one, plus font files the user brings. Both end up in `fonts::user_dir()`
//! and can be used on labels at once.
use crate::{fonts, sync::Http};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct LibraryFont {
    pub family: String,
    /// Sans, Serif, Condensed, Script, Mono, Barcode, Symbols.
    pub group: String,
    pub files: Vec<LibraryFile>,
    /// All its files are on this device.
    pub installed: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct LibraryFile {
    pub file: String,
    pub url: String,
    pub size: u64,
}

fn dir() -> PathBuf {
    fonts::user_dir()
}

/// File names are the library's own; anything else is refused.
fn safe(file: &str) -> Option<&str> {
    let ok = !file.is_empty()
        && !file.contains(['/', '\\', ':'])
        && !file.starts_with('.')
        && [".ttf", ".otf"]
            .iter()
            .any(|e| file.to_ascii_lowercase().ends_with(e));
    ok.then_some(file)
}

/// The fonts in the library, marked with whether each is already on this device. `server` is
/// the one this device uses ("" when none is chosen); a build with a server of its own gets
/// the fonts there when the chosen one has none.
pub fn catalogue(http: &dyn Http, server: &str) -> Result<Vec<LibraryFont>, String> {
    let own = crate::sync::service_url();
    match (server, own.as_str()) {
        ("", "") => Err("The font library is kept on a server, and this app is not connected to one. Add a font file instead.".into()),
        ("", own) => fetch(http, own),
        (server, own) => match fetch(http, server) {
            Ok(fonts) if !fonts.is_empty() => Ok(fonts),
            _ if !own.is_empty() && own != server => fetch(http, own),
            Ok(_) => Err("Your server has no fonts yet. Its owner can put them there, or add a font file here.".into()),
            Err(e) => Err(e),
        },
    }
}

fn fetch(http: &dyn Http, server: &str) -> Result<Vec<LibraryFont>, String> {
    let body = json!({ "path": "fonts:list", "args": {}, "format": "json" }).to_string();
    let reply = http
        .post(
            &format!("{server}/api/query"),
            "application/json",
            body.as_bytes(),
        )
        .map_err(|e| format!("Could not reach the font library ({e}). Check the internet connection."))?;
    let reply: Value = serde_json::from_slice(&reply)
        .map_err(|_| "The font library gave an unreadable answer. Try again.".to_string())?;
    if reply["status"] != "success" {
        return Err("The font library is not available right now. Try again later.".into());
    }
    let mut out: Vec<LibraryFont> = Vec::new();
    for f in reply["value"].as_array().into_iter().flatten() {
        let (Some(family), Some(file), Some(url)) = (
            f["family"].as_str(),
            f["file"].as_str().and_then(safe),
            f["url"].as_str(),
        ) else {
            continue;
        };
        let entry = LibraryFile {
            file: file.into(),
            url: url.into(),
            size: f["size"].as_f64().unwrap_or(0.) as u64,
        };
        match out.iter_mut().find(|x| x.family == family) {
            Some(x) => x.files.push(entry),
            None => out.push(LibraryFont {
                family: family.into(),
                group: f["group"].as_str().unwrap_or("Sans").into(),
                files: vec![entry],
                installed: false,
            }),
        }
    }
    for font in &mut out {
        font.installed = font.files.iter().all(|f| dir().join(&f.file).exists());
    }
    out.sort_by(|a, b| a.family.cmp(&b.family));
    Ok(out)
}

/// Downloads a library font and makes it usable.
pub fn install(http: &dyn Http, font: &LibraryFont) -> Result<(), String> {
    std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    for f in &font.files {
        let file = safe(&f.file).ok_or("Unexpected file name in the font library")?;
        let target = dir().join(file);
        if target.exists() {
            continue;
        }
        let bytes = http
            .get(&f.url)
            .map_err(|e| format!("Could not download {}: {e}", font.family))?;
        if ttf_parser::Face::parse(&bytes, 0).is_err() {
            return Err(format!(
                "The download of {} is damaged; try again",
                font.family
            ));
        }
        let part = target.with_extension("part");
        std::fs::write(&part, &bytes).map_err(|e| e.to_string())?;
        std::fs::rename(&part, &target).map_err(|e| e.to_string())?;
        fonts::register(&target)?;
    }
    Ok(())
}

/// A font the user has on this device, from the library or from a file.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Installed {
    pub family: String,
    pub files: Vec<String>,
}

/// Fonts added on this device, by family.
pub fn installed() -> Vec<Installed> {
    let mut out: Vec<Installed> = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir()) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(safe)
            .map(str::to_string)
        else {
            continue;
        };
        let Ok(data) = std::fs::read(&path) else {
            continue;
        };
        let Some(family) = family_of(&data) else {
            continue;
        };
        match out.iter_mut().find(|i| i.family == family) {
            Some(i) => i.files.push(name),
            None => out.push(Installed {
                family,
                files: vec![name],
            }),
        }
    }
    out.sort_by(|a, b| a.family.cmp(&b.family));
    out
}

fn family_of(data: &[u8]) -> Option<String> {
    let face = ttf_parser::Face::parse(data, 0).ok()?;
    let names = face.names();
    let pick = |id| {
        names
            .into_iter()
            .filter(|n| n.name_id == id)
            .find_map(|n| n.to_string())
    };
    pick(ttf_parser::name_id::TYPOGRAPHIC_FAMILY).or_else(|| pick(ttf_parser::name_id::FAMILY))
}

/// Removes a font from this device.
pub fn remove(family: &str) -> Result<(), String> {
    for font in installed().into_iter().filter(|i| i.family == family) {
        for file in font.files {
            let path = dir().join(file);
            fonts::unregister(&path);
            std::fs::remove_file(&path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Adds a TrueType or OpenType file the user chose. Returns its family name.
pub fn import(path: &Path) -> Result<String, String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    if data.len() > 30 * 1024 * 1024 {
        return Err("That font file is too large".into());
    }
    let family =
        family_of(&data).ok_or("This is not a font file the app can use (TrueType or OpenType)")?;
    let ext = if data.starts_with(b"OTTO") {
        "otf"
    } else {
        "ttf"
    };
    let base: String = family
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    let mut target = dir().join(format!("{base}.{ext}"));
    let mut n = 2;
    while target.exists() {
        if std::fs::read(&target).is_ok_and(|d| d == data) {
            return Ok(family);
        }
        target = dir().join(format!("{base}-{n}.{ext}"));
        n += 1;
    }
    std::fs::write(&target, &data).map_err(|e| e.to_string())?;
    fonts::register(&target)?;
    Ok(family)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Fake {
        font: Vec<u8>,
        asked: RefCell<Vec<String>>,
    }
    impl Http for Fake {
        fn post(&self, _url: &str, _ct: &str, _body: &[u8]) -> Result<Vec<u8>, String> {
            Ok(json!({ "status": "success", "value": [
                { "family": "Test Sans", "group": "Sans", "file": "TestSans-Regular.ttf", "size": 10, "url": "https://x/1" },
                { "family": "Test Sans", "group": "Sans", "file": "../evil.ttf", "size": 10, "url": "https://x/2" },
            ]}).to_string().into_bytes())
        }
        fn get(&self, url: &str) -> Result<Vec<u8>, String> {
            self.asked.borrow_mut().push(url.into());
            Ok(self.font.clone())
        }
    }

    /// Without a server there is nobody to ask; with one of your own, that one is asked.
    #[test]
    fn the_library_is_on_the_server_in_use() {
        struct Asked(RefCell<Vec<String>>, &'static str);
        impl Http for Asked {
            fn post(&self, url: &str, _ct: &str, _body: &[u8]) -> Result<Vec<u8>, String> {
                self.0.borrow_mut().push(url.into());
                Ok(self.1.as_bytes().to_vec())
            }
            fn get(&self, _url: &str) -> Result<Vec<u8>, String> {
                Err("not asked for".into())
            }
        }
        let own = crate::sync::service_url();
        let http = Asked(RefCell::default(), r#"{"status":"success","value":[]}"#);
        if own.is_empty() {
            let e = catalogue(&http, "").unwrap_err();
            assert!(e.contains("not connected to one"), "{e}");
            assert!(http.0.borrow().is_empty(), "nothing to ask");
            assert!(catalogue(&http, "http://192.168.1.5:3210").unwrap_err().contains("no fonts yet"));
        } else {
            let _ = catalogue(&http, "http://192.168.1.5:3210");
        }
        assert_eq!(http.0.borrow()[0], "http://192.168.1.5:3210/api/query");
    }

    #[test]
    #[cfg_attr(not(windows), ignore = "uses Windows' Arial as the font to install")]
    fn library_install_import_and_remove() {
        let tmp = std::env::temp_dir().join(format!("ls-fontlib-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::env::set_var("LABEL_STUDIO_USER_FONTS", &tmp);
        let system = std::env::var("WINDIR")
            .map(PathBuf::from)
            .unwrap_or_default()
            .join("Fonts");
        let font = std::fs::read(system.join("arial.ttf")).expect("arial");
        let http = Fake {
            font: font.clone(),
            asked: RefCell::new(vec![]),
        };

        let list = catalogue(&http, "http://own").unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].files.len(), 1, "unsafe file names are dropped");
        assert!(!list[0].installed);
        install(&http, &list[0]).unwrap();
        assert!(catalogue(&http, "http://own").unwrap()[0].installed);
        assert_eq!(installed().len(), 1);

        let src = tmp
            .join("..")
            .join(format!("ls-import-{}.ttf", std::process::id()));
        std::fs::write(&src, &font).unwrap();
        assert_eq!(import(&src).unwrap(), "Arial");
        assert!(fonts::is_installed("Arial"));
        remove("Arial").unwrap();
        assert!(installed().is_empty());
        let _ = std::fs::remove_file(src);
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
