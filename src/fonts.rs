//! Installed-font registry: resolves a family name plus bold/italic to font data.
//!
//! Label printers expose "device fonts" (e.g. "Xprinter Sans Serif") that exist only in
//! printer firmware; those resolve to a metrically similar installed face.
use ab_glyph::{Font, FontArc, FontRef, VariableFont};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, RwLock},
};

/// A font ready to set labels with: its outlines, and the same font for the shaper.
#[derive(Clone)]
pub struct LabelFont(Arc<Loaded>);

struct Loaded {
    outlines: FontArc,
    shaper: rustybuzz::Face<'static>,
    /// Drawn heavy already: bold text needs no thickening.
    bold: bool,
    /// The file it is in, and its place there.
    file: (&'static [u8], u32),
}

impl std::ops::Deref for LabelFont {
    type Target = FontArc;
    fn deref(&self) -> &FontArc {
        &self.0.outlines
    }
}

impl LabelFont {
    pub fn shaper(&self) -> &rustybuzz::Face<'static> {
        &self.0.shaper
    }

    /// Its file, and which of the fonts in it this is.
    pub fn file(&self) -> (&'static [u8], u32) {
        self.0.file
    }

    pub fn is_bold(&self) -> bool {
        self.0.bold
    }
}

/// The fonts in use, and the files they come from. A file is kept as long as the app runs:
/// labels are drawn from it on every thread, and a person uses a handful of them.
#[derive(Default)]
struct InUse {
    files: HashMap<PathBuf, &'static [u8]>,
    faces: HashMap<(PathBuf, u32, u32), LabelFont>,
}

fn in_use() -> &'static Mutex<InUse> {
    static IN_USE: OnceLock<Mutex<InUse>> = OnceLock::new();
    IN_USE.get_or_init(Default::default)
}

fn open(path: &Path, index: u32, wght: Option<f32>, bold: bool) -> Option<LabelFont> {
    let mut used = in_use().lock().ok()?;
    let key = (path.to_path_buf(), index, wght.map_or(0, |w| w as u32));
    if let Some(font) = used.faces.get(&key) {
        return Some(font.clone());
    }
    let data = match used.files.get(path) {
        Some(data) => *data,
        None => {
            let data: &'static [u8] = Box::leak(std::fs::read(path).ok()?.into_boxed_slice());
            used.files.insert(path.to_path_buf(), data);
            data
        }
    };
    let mut outlines = FontRef::try_from_slice_and_index(data, index).ok()?;
    let mut shaper = rustybuzz::Face::from_slice(data, index)?;
    if let Some(w) = wght {
        outlines.set_variation(b"wght", w);
        shaper.set_variations(&[rustybuzz::Variation { tag: rustybuzz::ttf_parser::Tag::from_bytes(b"wght"), value: w }]);
    }
    let font = LabelFont(Arc::new(Loaded { outlines: FontArc::new(outlines), shaper, bold, file: (data, index) }));
    used.faces.insert(key, font.clone());
    Some(font)
}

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
    /// The writing systems it has letters for, a bit each (see `SCRIPTS`).
    #[serde(default)]
    scripts: u64,
}

/// Writing systems a text font may lack: their letters, and one every font for them has.
const SCRIPTS: [(std::ops::RangeInclusive<u32>, char); 43] = [
    (0x0370..=0x03ff, 'α'),
    (0x0400..=0x052f, 'ж'),
    (0x0530..=0x058f, 'ա'),
    (0x0590..=0x05ff, 'ש'),
    (0x0600..=0x06ff, 'ع'),
    (0x0700..=0x074f, 'ܐ'),
    (0x0750..=0x077f, 'ݐ'),
    (0x0780..=0x07bf, 'ހ'),
    (0x08a0..=0x08ff, 'ࢠ'),
    (0x0900..=0x097f, 'क'),
    (0x0980..=0x09ff, 'ক'),
    (0x0a00..=0x0a7f, 'ਕ'),
    (0x0a80..=0x0aff, 'ક'),
    (0x0b00..=0x0b7f, 'କ'),
    (0x0b80..=0x0bff, 'க'),
    (0x0c00..=0x0c7f, 'క'),
    (0x0c80..=0x0cff, 'ಕ'),
    (0x0d00..=0x0d7f, 'ക'),
    (0x0d80..=0x0dff, 'ක'),
    (0x0e00..=0x0e7f, 'ก'),
    (0x0e80..=0x0eff, 'ກ'),
    (0x0f00..=0x0fff, 'ཀ'),
    (0x1000..=0x109f, 'က'),
    (0x10a0..=0x10ff, 'ა'),
    (0x1100..=0x11ff, 'ᄀ'),
    (0x1200..=0x139f, 'አ'),
    (0x13a0..=0x13ff, 'Ꭰ'),
    (0x1400..=0x167f, 'ᐁ'),
    (0x1780..=0x17ff, 'ក'),
    (0x1800..=0x18af, 'ᠠ'),
    (0x1950..=0x197f, 'ᥐ'),
    (0x1980..=0x19df, 'ᦀ'),
    (0x1c50..=0x1c7f, 'ᱚ'),
    (0x2d30..=0x2d7f, 'ⴰ'),
    (KANA, 'あ'),
    (0x3100..=0x312f, 'ㄅ'),
    (0x3130..=0x318f, 'ㄱ'),
    (0x3400..=0x4dbf, '㐀'),
    (0x4e00..=0x9fff, '中'),
    (0xa000..=0xa4cf, 'ꀀ'),
    (0xabc0..=0xabff, 'ꯀ'),
    (0xac00..=0xd7af, '가'),
    (0xff00..=0xffef, 'Ａ'),
];
const KANA: std::ops::RangeInclusive<u32> = 0x3000..=0x30ff;

/// Where to look first for a letter: the everyday text fonts of Windows, Android, macOS and
/// Linux for each writing system, then symbols.
const LENDERS: [&str; 44] = [
    "nirmala ui", "segoe ui", "leelawadee ui", "myanmar text", "microsoft himalaya", "ebrima", "gadugi", "javanese text", "mongolian baiti",
    "microsoft yahei", "microsoft jhenghei", "malgun gothic", "yu gothic", "ms gothic", "simsun",
    "noto sans", "noto naskh arabic", "noto sans arabic", "noto sans hebrew", "noto sans devanagari", "noto sans bengali", "noto sans tamil", "noto sans thai",
    "noto sans cjk sc", "noto sans sc", "noto sans cjk jp", "noto sans jp", "noto sans cjk kr", "noto sans kr", "pingfang sc", "hiragino sans", "apple sd gothic neo", "geeza pro", "kohinoor devanagari", "tamil sangam mn",
    "droid sans fallback", "wenquanyi zen hei", "dejavu sans", "freesans",
    "segoe ui symbol", "noto sans symbols", "noto sans symbols2", "noto emoji", "segoe ui emoji",
];
/// The same for Japanese: a Chinese font has its letters too, but draws them another way.
const JAPANESE: [&str; 7] = ["yu gothic", "meiryo", "ms gothic", "noto sans cjk jp", "noto sans jp", "hiragino sans", "source han sans"];

/// An installed font that has the letter `c`, near the wanted style. None when no font has it.
pub fn with_letter(c: char, bold: bool, italic: bool) -> Option<LabelFont> {
    // Every font has pictures of its own in the private area: another one's would be wrong.
    if matches!(c, '\u{e000}'..='\u{f8ff}') {
        return None;
    }
    let registry = registry();
    if let Some(known) = registry.lent.lock().ok()?.get(&(c, bold, italic)) {
        return known.clone();
    }
    let script = SCRIPTS.iter().position(|(range, _)| range.contains(&(c as u32)));
    let mut found: Vec<(usize, String, Face)> = Vec::new();
    for (name, faces) in registry.families.read().ok()?.iter() {
        let first = if KANA.contains(&(c as u32)) { JAPANESE.iter().position(|l| l == name) } else { None };
        let rank = first.or_else(|| LENDERS.iter().position(|l| l == name).map(|i| i + JAPANESE.len()));
        let has = |f: &&Face| script.is_some_and(|s| f.scripts & (1 << s) != 0);
        // A letter of no listed writing system (a symbol) is only looked for in the fonts above.
        if rank.is_none() && !faces.iter().any(|f| has(&f)) || script.is_some() && !faces.iter().any(|f| has(&f)) {
            continue;
        }
        // Fonts nobody thought of come after: plain ones first.
        let rank = rank.unwrap_or(100 + 50 * usize::from(["serif", "mono", "script", "display", "hand"].iter().any(|w| name.contains(w))) + usize::from(!name.starts_with("noto sans")));
        if let Some(face) = pick(faces, bold, italic) {
            found.push((rank, name.clone(), face.clone()));
        }
    }
    found.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    let lender = found.iter().take(LENDERS.len()).filter_map(|(_, _, face)| load(face)).find(|f| {
        let id = f.glyph_id(c);
        // Coloured emoji fonts hold pictures, which a label cannot use.
        id.0 != 0 && (c.is_whitespace() || f.outline(id).is_some_and(|o| !o.curves.is_empty()))
    });
    registry.lent.lock().ok()?.insert((c, bold, italic), lender.clone());
    lender
}

struct Registry {
    families: RwLock<HashMap<String, Vec<Face>>>,
    names: RwLock<Vec<String>>,
    /// Which font lends a letter, once looked up.
    lent: Mutex<HashMap<(char, bool, bool), Option<LabelFont>>>,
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
    format!("v3-{}-{bytes}-{newest}", files.len())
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
            let tables = face.tables();
            let drawn = tables.glyf.is_some() || tables.cff.is_some() || tables.cff2.is_some();
            let scripts = SCRIPTS.iter().enumerate().filter(|(_, (_, letter))| drawn && face.glyph_index(*letter).is_some()).fold(0, |bits, (i, _)| bits | 1 << i);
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
                        scripts,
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
                scripts,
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
        lent: Mutex::new(HashMap::new()),
    };
    registry.insert(faces);
    registry
}

impl Registry {
    /// Other fonts are there now: ask again which one has a letter.
    fn forget_lent(&self) {
        if let Ok(mut lent) = self.lent.lock() {
            lent.clear();
        }
    }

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
        self.forget_lent();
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
    registry.forget_lent();
    if let Ok(mut used) = in_use().lock() {
        used.faces.retain(|(p, _, _), _| p != path);
        used.files.remove(path);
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
pub fn default_face() -> Option<LabelFont> {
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
            .and_then(|(p, _)| open(p, 0, None, false))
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

fn load(face: &Face) -> Option<LabelFont> {
    open(&face.path, face.index, face.wght, face.bold)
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
pub fn resolve(family: &str, bold: bool, italic: bool) -> Option<LabelFont> {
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
