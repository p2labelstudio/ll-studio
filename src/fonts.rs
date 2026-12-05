//! Installed-font registry: resolves a family name plus bold/italic to font data.
//!
//! Label printers expose "device fonts" (e.g. "Xprinter Sans Serif") that exist only in
//! printer firmware; those resolve to a metrically similar installed face.
use ab_glyph::{FontArc, VariableFont};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock, RwLock},
};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct Face {
    family: String,
    path: PathBuf,
    index: u32,
    bold: bool,
    italic: bool,
    /// Weight to select in a variable font.
    #[serde(default)]
    wght: Option<f32>,
}

struct Registry {
    families: RwLock<HashMap<String, Vec<Face>>>,
    names: RwLock<Vec<String>>,
    loaded: Mutex<HashMap<(PathBuf, u32, u32), FontArc>>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Index {
    fingerprint: String,
    faces: Vec<Face>,
}

fn font_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    // Fonts shipped with the app (the mobile app sets this).
    if let Some(dir) = std::env::var_os("LABEL_STUDIO_FONTS") {
        dirs.push(PathBuf::from(dir));
    }
    // Fonts the user added from the font library or from a file.
    dirs.push(user_dir());
    if cfg!(target_os = "android") {
        dirs.push(PathBuf::from("/system/fonts"));
        dirs.push(PathBuf::from("/product/fonts"));
        return dirs;
    }
    dirs.extend(crate::paths::system_font_dirs());
    dirs
}

/// Where fonts from the font library and font files the user adds are kept.
pub fn user_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("LABEL_STUDIO_USER_FONTS") {
        return PathBuf::from(dir);
    }
    crate::paths::local_data()
        .map(|d| d.join("Label Studio").join("Fonts"))
        .unwrap_or_else(|| std::env::temp_dir().join("label-studio-fonts"))
}

fn font_files() -> Vec<(PathBuf, std::fs::Metadata)> {
    let mut files = Vec::new();
    let mut queue = font_dirs();
    let mut seen = 0;
    while let Some(dir) = queue.pop() {
        seen += 1;
        if seen > 2000 {
            break;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                queue.push(path);
                continue;
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase);
            if matches!(ext.as_deref(), Some("ttf" | "otf" | "ttc")) {
                if let Ok(meta) = entry.metadata() {
                    files.push((path, meta));
                }
            }
        }
    }
    files
}

fn fingerprint(files: &[(PathBuf, std::fs::Metadata)]) -> String {
    let bytes: u64 = files.iter().map(|(_, m)| m.len()).sum();
    let newest = files
        .iter()
        .filter_map(|(_, m)| m.modified().ok())
        .max()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    format!("v2-{}-{bytes}-{newest}", files.len())
}

fn index_path() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("LABEL_STUDIO_CACHE") {
        return Some(PathBuf::from(dir).join("font-index.json"));
    }
    crate::paths::local_data().map(|d| d.join("Label Studio").join("font-index.json"))
}

fn parse_faces(files: &[(PathBuf, std::fs::Metadata)]) -> Vec<Face> {
    files
        .iter()
        .flat_map(|(path, _)| parse_file(path))
        .collect()
}

/// The faces in one font file. A variable font with a weight axis gives a regular and
/// a bold face.
fn parse_file(path: &Path) -> Vec<Face> {
    let mut faces = Vec::new();
    {
        let Ok(data) = std::fs::read(path) else {
            return faces;
        };
        let count = ttf_parser::fonts_in_collection(&data).unwrap_or(1);
        for index in 0..count {
            let Ok(face) = ttf_parser::Face::parse(&data, index) else {
                continue;
            };
            let family = face
                .names()
                .into_iter()
                .filter(|n| n.name_id == ttf_parser::name_id::TYPOGRAPHIC_FAMILY)
                .chain(
                    face.names()
                        .into_iter()
                        .filter(|n| n.name_id == ttf_parser::name_id::FAMILY),
                )
                .find_map(|n| n.to_string());
            let Some(family) = family else { continue };
            let italic = face.is_italic();
            let weight = face
                .variation_axes()
                .into_iter()
                .find(|a| a.tag == ttf_parser::Tag::from_bytes(b"wght"));
            if let Some(axis) = weight {
                for (bold, w) in [(false, 400f32), (true, 700f32)] {
                    let w = w.clamp(axis.min_value, axis.max_value);
                    faces.push(Face {
                        family: family.clone(),
                        path: path.to_path_buf(),
                        index,
                        bold,
                        italic,
                        wght: Some(w),
                    });
                }
                continue;
            }
            faces.push(Face {
                family,
                path: path.to_path_buf(),
                index,
                bold: face.is_bold() || face.weight().to_number() >= 600,
                italic,
                wght: None,
            });
        }
    }
    faces
}

/// Builds the family index, reusing a cached copy while the font folders are unchanged.
fn scan() -> Registry {
    let files = font_files();
    let print = fingerprint(&files);
    let cached = index_path()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice::<Index>(&b).ok())
        .filter(|i| i.fingerprint == print);
    let faces = match cached {
        Some(index) => index.faces,
        None => {
            let faces = parse_faces(&files);
            if let Some(path) = index_path() {
                let _ = std::fs::create_dir_all(path.parent().unwrap());
                let index = Index {
                    fingerprint: print,
                    faces: faces.clone(),
                };
                if let Ok(json) = serde_json::to_vec(&index) {
                    let _ = std::fs::write(path, json);
                }
            }
            faces
        }
    };
    let registry = Registry {
        families: RwLock::new(HashMap::new()),
        names: RwLock::new(Vec::new()),
        loaded: Mutex::new(HashMap::new()),
    };
    registry.insert(faces);
    registry
}

impl Registry {
    fn insert(&self, faces: Vec<Face>) -> Vec<String> {
        let mut added = Vec::new();
        let (Ok(mut families), Ok(mut names)) = (self.families.write(), self.names.write()) else {
            return added;
        };
        for face in faces {
            if !names.contains(&face.family) {
                names.push(face.family.clone());
            }
            if !added.contains(&face.family) {
                added.push(face.family.clone());
            }
            let list = families.entry(face.family.to_lowercase()).or_default();
            list.retain(|f| {
                !(f.path == face.path
                    && f.index == face.index
                    && f.wght == face.wght
                    && f.bold == face.bold)
            });
            list.push(face);
        }
        names.sort_by_key(|n| n.to_lowercase());
        added
    }
}

/// Makes the fonts in a file usable at once (after a download or an import). Returns
/// the family names it holds.
pub fn register(path: &Path) -> Result<Vec<String>, String> {
    let faces = parse_file(path);
    if faces.is_empty() {
        return Err("This is not a font file the app can use (TrueType or OpenType)".into());
    }
    Ok(registry().insert(faces))
}

/// Forgets the fonts from a file that is being removed.
pub fn unregister(path: &Path) {
    let registry = registry();
    if let (Ok(mut families), Ok(mut names)) = (registry.families.write(), registry.names.write()) {
        families
            .values_mut()
            .for_each(|faces| faces.retain(|f| f.path != path));
        families.retain(|_, faces| !faces.is_empty());
        names.retain(|n| families.contains_key(&n.to_lowercase()));
    }
    if let Ok(mut loaded) = registry.loaded.lock() {
        loaded.retain(|(p, _, _), _| p != path);
    }
}

fn registry() -> &'static Registry {
    static REGISTRY: OnceLock<Registry> = OnceLock::new();
    REGISTRY.get_or_init(scan)
}

/// Families shown in the font picker, sorted.
pub fn families() -> Vec<String> {
    registry()
        .names
        .read()
        .map(|n| n.clone())
        .unwrap_or_default()
}

/// The default UI/label face without building the registry (fast start-up).
pub fn default_face() -> Option<FontArc> {
    // Windows, Android, then the usual faces of macOS and Linux desktops.
    let files = [
        "segoeui.ttf",
        "arial.ttf",
        "roboto-regular.ttf",
        "notosans-regular.ttf",
        "arial unicode.ttf",
        "dejavusans.ttf",
        "liberationsans-regular.ttf",
        "ubuntu-r.ttf",
        "cantarell-regular.otf",
        "freesans.ttf",
    ];
    let found = font_files();
    files.iter().find_map(|want| {
        found
            .iter()
            .find(|(p, _)| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.eq_ignore_ascii_case(want))
            })
            .and_then(|(p, _)| std::fs::read(p).ok())
            .and_then(|bytes| FontArc::try_from_vec(bytes).ok())
    })
}

/// Printer-resident fonts have no outline on the PC; pick the closest installed face.
fn substitute(family: &str) -> &str {
    let lower = family.to_ascii_lowercase();
    if lower.is_empty() {
        "segoe ui"
    } else if lower.contains("mono") || lower.contains("courier") {
        "courier new"
    } else if lower.contains("serif") && !lower.contains("sans") {
        "times new roman"
    } else {
        "arial"
    }
}

fn load(face: &Face) -> Option<FontArc> {
    let registry = registry();
    let key = (
        face.path.clone(),
        face.index,
        face.wght.map_or(0, |w| w as u32),
    );
    if let Some(font) = registry.loaded.lock().ok()?.get(&key) {
        return Some(font.clone());
    }
    let data = std::fs::read(&face.path).ok()?;
    let mut font = ab_glyph::FontVec::try_from_vec_and_index(data, face.index).ok()?;
    if let Some(w) = face.wght {
        font.set_variation(b"wght", w);
    }
    let font = FontArc::new(font);
    registry.loaded.lock().ok()?.insert(key, font.clone());
    Some(font)
}

fn pick(faces: &[Face], bold: bool, italic: bool) -> Option<&Face> {
    faces
        .iter()
        .min_by_key(|f| (f.bold != bold) as u8 * 2 + (f.italic != italic) as u8)
}

/// Whether a family is installed (rather than substituted).
pub fn is_installed(family: &str) -> bool {
    registry()
        .families
        .read()
        .is_ok_and(|f| f.contains_key(&family.to_lowercase()))
}

/// Resolves a family to a loaded font, falling back to a similar installed face.
pub fn resolve(family: &str, bold: bool, italic: bool) -> Option<FontArc> {
    let registry = registry();
    // The last entries are the Android system faces.
    let candidates = [
        family.to_lowercase(),
        substitute(family).to_string(),
        "segoe ui".into(),
        "arial".into(),
        "roboto".into(),
        "noto sans".into(),
    ];
    for name in candidates {
        let face = registry
            .families
            .read()
            .ok()?
            .get(&name)
            .and_then(|faces| pick(faces, bold, italic).cloned());
        if let Some(font) = face.as_ref().and_then(load) {
            return Some(font);
        }
    }
    None
}

/// Whether the resolved face already carries the requested weight; when it does not,
/// the renderer emboldens the outline itself.
pub fn has_true_bold(family: &str) -> bool {
    let Ok(families) = registry().families.read() else {
        return false;
    };
    [family.to_lowercase(), substitute(family).to_string()]
        .iter()
        .find_map(|name| families.get(name))
        .is_some_and(|faces| faces.iter().any(|f| f.bold))
}

#[cfg(test)]
mod tests {
    #[test]
    #[cfg_attr(not(windows), ignore = "checks the fonts Windows installs (Arial and friends)")]
    fn device_fonts_resolve_to_installed_faces() {
        assert!(super::resolve("Xprinter Sans Serif", true, false).is_some());
        assert!(super::resolve("4BARCODE Sans Serif", false, false).is_some());
        assert!(super::resolve("", false, false).is_some());
        assert!(super::is_installed("Arial"));
    }
}
