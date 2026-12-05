//! Document formats: Label Studio projects (`.lsp`, JSON), Weida `.wdfx` and
//! BarTender `.btw`.
pub mod btw;
pub mod wdfx;

use crate::model::Project;
use ab_glyph::FontArc;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    Project,
    Wdfx,
    Btw,
}
impl Format {
    pub fn of(path: &Path) -> Self {
        match path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("wdfx") => Self::Wdfx,
            Some("btw") => Self::Btw,
            _ => Self::Project,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Project => "LL Studio",
            Self::Wdfx => "Weida",
            Self::Btw => "BarTender",
        }
    }
}

pub const OPEN_EXTENSIONS: &[&str] = &["lsp", "json", "wdfx", "btw"];

/// Writes through a temporary file so an interrupted save never truncates a template.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension(format!(
        "{}.tmp",
        path.extension().and_then(|e| e.to_str()).unwrap_or("")
    ));
    std::fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("{}: {e}", path.display())
    })
}

/// Opens any supported document; returns the project and a status message.
pub fn open(path: &Path, font: &FontArc) -> Result<(Project, String), String> {
    let mut project = match Format::of(path) {
        Format::Btw => {
            let project = btw::load(path, font)?;
            let skipped = project.wdfx_meta.get("btSkipped").cloned();
            let message = match skipped {
                Some(s) => format!("Opened BarTender document; not imported: {s}"),
                None => format!(
                    "Opened BarTender document with {} objects",
                    project.elements.len()
                ),
            };
            return Ok((project, message));
        }
        Format::Wdfx => {
            let imported = wdfx::load(path)?;
            let mut project = imported.project;
            if project.name.trim().is_empty() {
                project.name = file_stem(path);
            }
            return Ok((project, format!("Opened Weida template {}", imported.name)));
        }
        Format::Project => {
            let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
            serde_json::from_slice::<Project>(&bytes).map_err(|e| format!("Project file: {e}"))?
        }
    };
    project.normalize();
    project.validate()?;
    Ok((project, "Project opened".into()))
}

/// Saves in the format implied by the extension. BarTender saving patches `native_source`.
pub fn save(
    path: &Path,
    project: &Project,
    native_source: Option<&Path>,
    font: &FontArc,
) -> Result<String, String> {
    match Format::of(path) {
        Format::Project => {
            project.validate()?;
            let mut copy = project.clone();
            copy.wdfx_meta.retain(|k, _| !k.starts_with("bt"));
            let json = serde_json::to_vec_pretty(&copy).map_err(|e| e.to_string())?;
            write_atomic(path, &json)?;
            Ok("Saved LL Studio project with embedded images and data".into())
        }
        Format::Wdfx => {
            wdfx::save(path, project, &file_stem(path))?;
            Ok("Saved Weida template with embedded images and data".into())
        }
        Format::Btw => {
            let source = native_source.ok_or(
                "New BarTender documents cannot be created natively. Open the .btw you want to \
                 update, or save as .lsp / .wdfx.",
            )?;
            let original =
                std::fs::read(source).map_err(|e| format!("{}: {e}", source.display()))?;
            let bytes = btw::save(&original, project, font)?;
            write_atomic(path, &bytes)?;
            Ok("Saved BarTender document natively".into())
        }
    }
}

pub fn file_stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
