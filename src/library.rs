//! Template library: every label the user imports or saves, kept as a self-contained
//! copy (images and data embedded) with a thumbnail and an index.
//!
//! Layout of the library folder:
//! ```text
//! index.json          { version, templates: [Meta…] }
//! <id>.lsp            the template (Label Studio project JSON)
//! <id>.png            thumbnail
//! ```
//! Each entry has a stable id, timestamps, a revision counter and a tombstone flag so a
//! future cloud sync can merge libraries without losing deletions.
use crate::{
    formats,
    model::{Calibration, Project},
};
use crate::fonts::LabelFont;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Meta {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub tag: String,
    pub width: f32,
    pub height: f32,
    /// Original file the template was imported from or saved to, if any.
    #[serde(default)]
    pub source: Option<String>,
    /// "btw", "wdfx" or "lsp".
    pub format: String,
    pub created: u64,
    pub modified: u64,
    /// Increments on every change (for sync conflict detection).
    pub revision: u64,
    #[serde(default)]
    pub records: usize,
    #[serde(default)]
    pub objects: usize,
    /// Deleted locally; kept so a sync can propagate the deletion.
    #[serde(default)]
    pub deleted: bool,
    /// Lower-case text of the label's objects and data, for search.
    #[serde(default)]
    pub text: String,
    /// Kept in the cloud and on the account's other devices.
    #[serde(default)]
    pub cloud: bool,
    /// The revision the cloud holds; 0 when it was never uploaded.
    #[serde(default)]
    pub synced: u64,
    /// When it last changed, in milliseconds (the newest change wins a sync).
    #[serde(default)]
    pub stamp: u64,
    /// Starred, to find it quickly.
    #[serde(default)]
    pub favourite: bool,
    /// SHA-256 of the source file when it and this entry last held the same label.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source_hash: String,
    /// This entry's revision at that moment.
    #[serde(default)]
    pub source_revision: u64,
}

/// How a label file relates to the entry kept from it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileState {
    /// No entry was made from this file.
    New,
    /// Both hold the same label.
    Same(String),
    /// The entry was changed since (here or on another device); the file was not.
    SavedIsNewer(String),
    /// The file holds something else now: a newer version, or another label under its name.
    Differ(String),
}

impl Meta {
    /// True when every word of `query` appears somewhere in the template: its name,
    /// tag, size, format, the text on the label or its data. Case and order do not
    /// matter, so "x1 mrp" finds "X1 YW MRP 60x40".
    pub fn matches(&self, query: &str) -> bool {
        let query = query.to_lowercase();
        let words: Vec<&str> = query.split_whitespace().collect();
        if words.is_empty() {
            return true;
        }
        let head = format!(
            "{} {} {} {:.0}x{:.0} {:.0}×{:.0}",
            self.name.to_lowercase(),
            self.tag.to_lowercase(),
            match self.format.as_str() {
                "btw" => "bartender",
                "wdfx" => "weida",
                _ => "label studio",
            },
            self.width,
            self.height,
            self.width,
            self.height
        );
        words
            .iter()
            .all(|w| head.contains(w) || self.text.contains(w))
    }
}

/// Searchable text of a label: object names and contents, data headers and values.
fn search_text(project: &Project) -> String {
    const LIMIT: usize = 64 * 1024;
    let mut out = String::new();
    let mut push = |s: &str| {
        if out.len() < LIMIT && !s.trim().is_empty() {
            out.push_str(&s.to_lowercase());
            out.push('\n');
        }
    };
    for e in &project.elements {
        push(&e.name);
        push(&e.content);
    }
    if let Some(data) = &project.data {
        push(&data.name);
        for h in &data.headers {
            push(h);
        }
        for row in &data.rows {
            push(&row.join("\t"));
        }
    }
    out.truncate(out.floor_char_boundary(LIMIT));
    out
}

mod storage;

#[derive(Clone, Serialize, Deserialize, Default)]
struct Index {
    version: u32,
    templates: Vec<Meta>,
}

pub struct Library {
    dir: PathBuf,
    index: Index,
    hash: Option<[u8; 32]>,
    warning: Option<String>,
    /// New labels are kept in the cloud from the start (in a team they are the team's).
    pub share_new: bool,
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn new_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!("t{nanos:x}")
}

fn file_hash(path: &Path) -> String {
    use sha2::{Digest, Sha256};
    std::fs::read(path).map_or_else(|_| String::new(), |b| format!("{:x}", Sha256::digest(&b)))
}

/// The label itself, without what a file format adds for its own use.
fn same_label(a: &Project, b: &Project) -> bool {
    let plain = |p: &Project| {
        let mut p = p.clone();
        p.wdfx_meta.retain(|k, _| !k.starts_with("bt"));
        serde_json::to_value(&p).ok()
    };
    plain(a) == plain(b)
}

fn same_path(a: &str, b: &Path) -> bool {
    let b = b.to_string_lossy();
    a.eq_ignore_ascii_case(&b)
}

/// Default library location: `Documents\Label Studio\Templates`, or the folder in the
/// `LABEL_STUDIO_LIBRARY` environment variable.
pub fn default_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("LABEL_STUDIO_LIBRARY") {
        return PathBuf::from(dir);
    }
    crate::paths::documents()
        .join("Label Studio")
        .join("Templates")
}

impl Library {
    pub fn open(dir: PathBuf) -> Result<Self, String> {
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let (index, hash) = match Self::read(&dir) {
            Ok(state) => state,
            Err(e) => return Ok(Self::read_only(dir, e)),
        };
        let mut library = Self {
            dir,
            index,
            hash,
            warning: None,
            share_new: false,
        };
        library.backfill_search_text();
        Ok(library)
    }

    pub(crate) fn read_only(dir: PathBuf, reason: String) -> Self {
        let warning = format!("{reason} Templates is read-only. Back up the folder and reopen the app. Use Save As for a separate copy.");
        Self {
            index: Self::fallback(&dir),
            dir,
            warning: Some(warning),
            hash: None,
            share_new: false,
        }
    }

    /// Libraries from before search covered label contents get their text added once.
    fn backfill_search_text(&mut self) {
        let missing: Vec<String> = self
            .index
            .templates
            .iter()
            .filter(|m| !m.deleted && m.text.is_empty())
            .map(|m| m.id.clone())
            .collect();
        if missing.is_empty() {
            return;
        }
        let mut next = self.index.clone();
        let mut changed = false;
        for id in missing {
            if let Ok(project) = self.load(&id) {
                let text = search_text(&project);
                if let Some(m) = next.templates.iter_mut().find(|m| m.id == id) {
                    m.text = if text.is_empty() { " ".into() } else { text };
                    changed = true;
                }
            }
        }
        if changed {
            let _ = self.commit(next, None);
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Visible templates, most recently changed first.
    pub fn list(&self) -> Vec<Meta> {
        let mut out: Vec<Meta> = self
            .index
            .templates
            .iter()
            .filter(|m| !m.deleted)
            .cloned()
            .collect();
        // Newest first; ties (saved in the same moment) by creation, then id, so the list
        // never reorders by itself between frames or runs.
        out.sort_by(|a, b| {
            (Self::stamp_of(b), b.created, &b.id).cmp(&(Self::stamp_of(a), a.created, &a.id))
        });
        out
    }

    pub fn get(&self, id: &str) -> Option<&Meta> {
        self.index
            .templates
            .iter()
            .find(|m| m.id == id && !m.deleted)
    }

    pub fn find_by_source(&self, path: &Path) -> Option<&Meta> {
        self.index
            .templates
            .iter()
            .find(|m| !m.deleted && m.source.as_deref().is_some_and(|s| same_path(s, path)))
    }

    /// Compares a label file (opened as `project`) with the entry kept from it.
    pub fn file_state(&self, path: &Path, project: &Project) -> FileState {
        let Some(m) = self.find_by_source(path) else { return FileState::New };
        let id = m.id.clone();
        if !m.source_hash.is_empty() {
            let file_changed = file_hash(path) != m.source_hash;
            match (file_changed, m.revision != m.source_revision) {
                (false, false) => return FileState::Same(id),
                (false, true) => return FileState::SavedIsNewer(id),
                // Another file may use the same place and name now, so contents decide.
                (true, _) => {}
            }
        }
        match self.load(&id) {
            Ok(saved) if same_label(&saved, project) => FileState::Same(id),
            _ => FileState::Differ(id),
        }
    }

    /// Before a label of its own is saved to `path`: the entry made from that file keeps its
    /// contents and stands alone from now on, instead of being replaced.
    pub fn release_source(&mut self, path: &Path, keep: Option<&str>) -> Result<(), String> {
        let other = |m: &Meta| Some(m.id.as_str()) != keep && m.source.as_deref().is_some_and(|s| same_path(s, path));
        if !self.index.templates.iter().any(other) {
            return Ok(());
        }
        let mut next = self.index.clone();
        for m in next.templates.iter_mut().filter(|m| other(m)) {
            m.source = None;
            m.source_hash.clear();
        }
        self.commit(next, None)
    }

    /// Keeps a label as a new entry of its own, not tied to the file it came from.
    pub fn store_copy(&mut self, project: &Project, path: &Path, font: &LabelFont) -> Result<String, String> {
        let mut meta = Self::metadata(new_id(), project, Some(path), self.share_new);
        let id = meta.id.clone();
        meta.source = None;
        meta.source_hash = file_hash(path);
        meta.source_revision = meta.revision;
        let mut copy = project.clone();
        copy.wdfx_meta.retain(|k, _| !k.starts_with("bt"));
        let json = serde_json::to_vec(&copy).map_err(|e| e.to_string())?;
        self.put(meta, Some(&json))?;
        let _ = self.write_thumbnail(&id, project, font);
        Ok(id)
    }

    /// The unchanged entry made from a file with exactly these contents, wherever it was.
    pub fn find_same_file(&self, path: &Path) -> Option<&Meta> {
        let hash = file_hash(path);
        self.index.templates.iter().find(|m| {
            !m.deleted && !hash.is_empty() && m.source_hash == hash && m.source_revision == m.revision
        })
    }

    pub fn project_path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.lsp"))
    }

    pub fn thumbnail_path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.png"))
    }

    /// Stores a template. Reuses `id` when given, else the entry imported from `source`,
    /// else creates a new one. Returns the id.
    pub fn store(
        &mut self,
        project: &Project,
        id: Option<&str>,
        source: Option<&Path>,
        font: &LabelFont,
    ) -> Result<String, String> {
        let existing = id
            .and_then(|i| self.get(i))
            .or_else(|| source.and_then(|s| self.find_by_source(s)))
            .map(|m| m.id.clone());
        let id = existing.clone().unwrap_or_else(new_id);
        let mut copy = project.clone();
        copy.wdfx_meta.retain(|k, _| !k.starts_with("bt"));
        let json = serde_json::to_vec(&copy).map_err(|e| e.to_string())?;
        let mut meta = Self::metadata(id.clone(), project, source, self.share_new);
        if let Some(path) = source {
            meta.source_hash = file_hash(path);
        }
        let mut meta = if let Some(old) = self.get(&id) {
            Meta {
                created: old.created,
                revision: old.revision + 1,
                format: if meta.source.is_some() {
                    meta.format
                } else {
                    old.format.clone()
                },
                source: meta.source.or_else(|| old.source.clone()),
                cloud: old.cloud,
                synced: old.synced,
                favourite: old.favourite,
                source_hash: if source.is_some() { meta.source_hash.clone() } else { old.source_hash.clone() },
                source_revision: old.source_revision,
                ..meta
            }
        } else {
            meta
        };
        if source.is_some() {
            meta.source_revision = meta.revision;
        }
        self.put(meta, Some(&json))?;
        let _ = self.write_thumbnail(&id, project, font);
        Ok(id)
    }

    fn metadata(id: String, project: &Project, source: Option<&Path>, share_new: bool) -> Meta {
        let format = source
            .map(|s| match formats::Format::of(s) {
                formats::Format::Btw => "btw",
                formats::Format::Wdfx => "wdfx",
                formats::Format::Zpl => "zpl",
                formats::Format::Project => "lsp",
            })
            .unwrap_or("lsp")
            .to_string();
        let t = now();
        Meta {
            id: id.clone(),
            name: if project.name.trim().is_empty() {
                source
                    .map(formats::file_stem)
                    .unwrap_or_else(|| "Untitled label".into())
            } else {
                project.name.clone()
            },
            tag: project.tag.clone(),
            width: project.width,
            height: project.height,
            source: source.map(|s| s.to_string_lossy().into_owned()),
            format,
            created: t,
            modified: t,
            revision: 1,
            records: project.data.as_ref().map_or(0, |d| d.count()),
            objects: project.elements.len(),
            deleted: false,
            text: search_text(project),
            cloud: share_new,
            synced: 0,
            stamp: now_ms(),
            favourite: false,
            source_hash: String::new(),
            source_revision: 0,
        }
    }

    fn write_thumbnail(&self, id: &str, project: &Project, font: &LabelFont) -> Result<(), String> {
        // Render at printer resolution and scale down: fine barcodes cannot be drawn at
        // thumbnail resolution and would fail the whole render.
        let longest = project.width.max(project.height).max(1.);
        let dpi = (360. / longest * 25.4).clamp(72., 300.);
        let image = [dpi, 203., 300., 600.]
            .into_iter()
            .filter(|d| *d >= dpi)
            .find_map(|d| {
                crate::render::render_preview_row(
                    project,
                    Calibration::default(),
                    d,
                    font,
                    false,
                    0,
                )
                .ok()
            })
            // An object with a wrong value is left out, so the picture still shows the label.
            .or_else(|| crate::render::render_preview(project, dpi.max(203.), font, 0).ok().map(|(image, _)| image))
            .ok_or("Label cannot be rendered")?;
        let k = (360. / image.width().max(image.height()) as f32).min(1.);
        let (w, h) = (
            (image.width() as f32 * k).round().max(1.),
            (image.height() as f32 * k).round().max(1.),
        );
        image::imageops::resize(
            &image,
            w as u32,
            h as u32,
            image::imageops::FilterType::Triangle,
        )
        .save(self.thumbnail_path(id))
        .map_err(|e| e.to_string())
    }

    /// Recreates a missing thumbnail. Returns whether one now exists.
    pub fn ensure_thumbnail(&self, id: &str, font: &LabelFont) -> bool {
        self.thumbnail_path(id).exists()
            || self
                .load(id)
                .is_ok_and(|p| self.write_thumbnail(id, &p, font).is_ok())
    }

    pub fn load(&self, id: &str) -> Result<Project, String> {
        Self::load_file(&self.project_path(id))
    }

    fn load_file(path: &Path) -> Result<Project, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("Template file: {e}"))?;
        let mut project: Project =
            serde_json::from_slice(&bytes).map_err(|e| format!("Template file: {e}"))?;
        project.normalize();
        project.validate()?;
        Ok(project)
    }

    pub fn rename(&mut self, id: &str, name: &str, tag: &str) -> Result<(), String> {
        let mut project = self.load(id)?;
        project.name = name.to_string();
        project.tag = tag.to_string();
        let json = serde_json::to_vec(&project).map_err(|e| e.to_string())?;
        let mut meta = self.get(id).cloned().ok_or("No such template")?;
        meta.name = name.to_owned();
        meta.tag = tag.to_owned();
        meta.modified = now();
        meta.stamp = now_ms();
        meta.revision += 1;
        self.put(meta, Some(&json))
    }

    pub fn duplicate(&mut self, id: &str, font: &LabelFont) -> Result<String, String> {
        let mut project = self.load(id)?;
        project.name = format!(
            "{} copy",
            self.get(id).map_or("Template", |m| m.name.as_str())
        );
        self.store(&project, None, None, font)
    }

    /// Removes the files and keeps a tombstone in the index.
    pub fn delete(&mut self, id: &str) -> Result<(), String> {
        let Some(mut m) = self.get(id).cloned() else {
            return Ok(());
        };
        m.deleted = true;
        m.modified = now();
        m.stamp = now_ms();
        m.revision += 1;
        self.put(m, None)
    }

    // ---------------- cloud sync ----------------

    /// Every entry, deleted ones included (a sync sends deletions too).
    pub fn entries(&self) -> &[Meta] {
        &self.index.templates
    }

    /// When an entry last changed, in milliseconds.
    pub fn stamp_of(m: &Meta) -> u64 {
        if m.stamp > 0 {
            m.stamp
        } else {
            m.modified * 1000
        }
    }

    /// Chooses whether a template is kept in the cloud.
    pub fn set_cloud(&mut self, id: &str, on: bool) -> Result<(), String> {
        let mut m = self.get(id).cloned().ok_or("No such template")?;
        if m.cloud != on {
            m.cloud = on;
            m.stamp = now_ms();
        }
        self.put(m, None)
    }

    pub fn set_favourite(&mut self, id: &str, on: bool) -> Result<(), String> {
        let mut m = self.get(id).cloned().ok_or("No such template")?;
        m.favourite = on;
        self.put(m, None)
    }

    /// The next account has no claim on local uploads or tombstones. Previously
    /// downloaded team labels still go through the workspace access check.
    pub(crate) fn detach_personal(&mut self, from_team: bool) -> Result<(), String> {
        let mut next = self.index.clone();
        for m in &mut next.templates {
            if from_team && m.cloud && !m.deleted && m.synced != 0 && m.synced == m.revision {
                continue;
            }
            m.cloud = false;
            m.synced = 0;
        }
        self.commit(next, None)
    }

    /// Records that the cloud now holds `revision` of a template (0: it holds none).
    pub fn mark_synced(&mut self, id: &str, revision: u64) -> Result<(), String> {
        let Some(mut m) = self.index.templates.iter().find(|m| m.id == id).cloned() else {
            return Ok(());
        };
        m.synced = revision;
        self.put(m, None)
    }

    /// Stores a template that arrived from another device under its own id.
    pub fn apply_remote(
        &mut self,
        id: &str,
        bytes: &[u8],
        stamp: u64,
        font: &LabelFont,
    ) -> Result<(), String> {
        let mut project: Project =
            serde_json::from_slice(bytes).map_err(|e| format!("Template from the cloud: {e}"))?;
        project.normalize();
        project.validate()?;
        let old = self.index.templates.iter().find(|m| m.id == id).cloned();
        let revision = old.as_ref().map_or(1, |m| m.revision + 1);
        let meta = Meta {
            id: id.to_string(),
            name: if project.name.trim().is_empty() {
                "Untitled label".into()
            } else {
                project.name.clone()
            },
            tag: project.tag.clone(),
            width: project.width,
            height: project.height,
            source: old.as_ref().and_then(|m| m.source.clone()),
            format: old
                .as_ref()
                .map_or_else(|| "lsp".to_string(), |m| m.format.clone()),
            created: old.as_ref().map_or(stamp / 1000, |m| m.created),
            modified: stamp / 1000,
            revision,
            records: project.data.as_ref().map_or(0, |d| d.count()),
            objects: project.elements.len(),
            deleted: false,
            text: search_text(&project),
            cloud: true,
            synced: revision,
            stamp,
            favourite: old.as_ref().is_some_and(|m| m.favourite),
            source_hash: old.as_ref().map(|m| m.source_hash.clone()).unwrap_or_default(),
            source_revision: old.as_ref().map_or(0, |m| m.source_revision),
        };
        self.put(meta, Some(bytes))?;
        let _ = self.write_thumbnail(id, &project, font);
        Ok(())
    }

    /// A template was deleted on another device (`keep`: only taken out of the cloud).
    pub fn apply_remote_delete(&mut self, id: &str, stamp: u64, keep: bool) -> Result<(), String> {
        let Some(mut m) = self.index.templates.iter().find(|m| m.id == id).cloned() else {
            return Ok(());
        };
        if keep || m.deleted {
            m.cloud = false;
            m.synced = 0;
        } else {
            m.deleted = true;
            m.modified = stamp / 1000;
            m.stamp = stamp;
            m.revision += 1;
            m.synced = m.revision;
        }
        self.put(m, None)
    }

    /// Imports files into the library; returns (imported, errors). A file never replaces a
    /// label that was changed since: it is then kept as a label of its own.
    pub fn import_files(&mut self, paths: &[PathBuf], font: &LabelFont) -> (usize, Vec<String>) {
        let mut ok = 0;
        let mut errors = Vec::new();
        for path in paths {
            let imported = formats::open(path, font).and_then(|(mut p, _)| match self.file_state(path, &p) {
                FileState::Same(id) | FileState::SavedIsNewer(id) => Ok(id),
                FileState::New => self.store(&p, None, Some(path), font),
                FileState::Differ(_) => {
                    p.name = format!("{} (from file)", p.name);
                    self.store_copy(&p, path, font)
                }
            });
            match imported {
                Ok(_) => ok += 1,
                Err(e) => errors.push(format!("{}: {e}", formats::file_stem(path))),
            }
        }
        (ok, errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Element, Kind};

    fn temp_library(name: &str) -> Library {
        let dir = std::env::temp_dir().join(format!("ls-library-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Library::open(dir).unwrap()
    }

    #[test]
    fn damaged_and_missing_indexes_keep_the_last_good_copy_read_only() {
        let font = crate::render::load_font().unwrap();
        let mut lib = temp_library("damaged-index");
        let id = lib.store(&Project::default(), None, None, &font).unwrap();
        lib.set_favourite(&id, true).unwrap();
        lib.set_cloud(&id, true).unwrap();
        let path = lib.dir.join("index.json");
        std::fs::write(&path, b"broken").unwrap();
        for damaged in [true, false] {
            if !damaged {
                std::fs::remove_file(&path).unwrap();
            }
            let mut recovered = Library::open(lib.dir.clone()).unwrap();
            assert!(recovered.warning().is_some());
            assert!(recovered.get(&id).unwrap().favourite);
            assert!(!recovered.get(&id).unwrap().cloud);
            assert!(recovered.load(&id).is_ok());
            assert!(recovered
                .store(&Project::default(), None, None, &font)
                .is_err());
            assert!(recovered.delete(&id).is_err());
            assert!(lib.project_path(&id).is_file());
            assert_eq!(path.exists(), damaged);
            if damaged {
                assert_eq!(std::fs::read(&path).unwrap(), b"broken");
            }
        }
    }

    #[test]
    fn legacy_library_seeds_backup_and_can_recover_without_it() {
        let font = crate::render::load_font().unwrap();
        let mut lib = temp_library("legacy-index");
        let id = lib.store(&Project::default(), None, None, &font).unwrap();
        let backup = lib.dir.join("index.backup.json");
        std::fs::remove_file(&backup).unwrap();
        assert!(Library::open(lib.dir.clone()).unwrap().warning().is_none());
        assert!(backup.is_file());
        std::fs::remove_file(&backup).unwrap();
        std::fs::write(lib.dir.join("index.json"), b"bad").unwrap();
        std::fs::write(lib.dir.join("broken.lsp"), b"bad").unwrap();
        let recovered = Library::open(lib.dir.clone()).unwrap();
        assert!(recovered.warning().is_some());
        assert_eq!(recovered.list().len(), 1);
        assert_eq!(recovered.list()[0].id, id);
        assert!(recovered.load(&id).is_ok());
        assert!(!backup.exists());
    }

    #[test]
    fn failed_index_writes_keep_old_metadata_and_project_bytes() {
        let font = crate::render::load_font().unwrap();
        let mut lib = temp_library("index-rollback");
        let mut p = Project::default();
        p.name = "Before".into();
        let id = lib.store(&p, None, None, &font).unwrap();
        let before = std::fs::read(lib.project_path(&id)).unwrap();
        // A directory blocks creation of the temporary index even as an administrator.
        std::fs::create_dir(lib.dir.join("index.json.tmp")).unwrap();
        assert!(lib.rename(&id, "After", "tag").is_err());
        assert!(lib.set_cloud(&id, true).is_err());
        assert!(lib.delete(&id).is_err());
        assert!(lib.apply_remote_delete(&id, 50, false).is_err());
        p.name = "Remote".into();
        assert!(lib
            .apply_remote(&id, &serde_json::to_vec(&p).unwrap(), 50, &font)
            .is_err());
        assert!(lib.store(&p, None, None, &font).is_err());
        assert_eq!(lib.list().len(), 1);
        assert_eq!(lib.get(&id).unwrap().name, "Before");
        assert!(!lib.get(&id).unwrap().cloud);
        assert_eq!(std::fs::read(lib.project_path(&id)).unwrap(), before);
        let reopened = Library::open(lib.dir.clone()).unwrap();
        assert_eq!(reopened.load(&id).unwrap().name, "Before");
        assert_eq!(reopened.get(&id).unwrap().revision, 1);
        assert_eq!(
            std::fs::read_dir(lib.dir())
                .unwrap()
                .flatten()
                .filter(|f| f.path().extension().is_some_and(|e| e == "lsp"))
                .count(),
            1
        );
    }

    #[test]
    fn stale_window_cannot_undo_another_windows_changes() {
        let font = crate::render::load_font().unwrap();
        let mut first = temp_library("window-conflict");
        let id = first.store(&Project::default(), None, None, &font).unwrap();
        let mut second = Library::open(first.dir.clone()).unwrap();
        first.rename(&id, "Saved elsewhere", "").unwrap();
        assert!(second.rename(&id, "Stale edit", "").is_err());
        assert!(second.delete(&id).is_err());
        assert_eq!(first.load(&id).unwrap().name, "Saved elsewhere");
    }

    #[test]
    fn search_matches_words_in_any_order_and_inside_labels() {
        let font = crate::render::load_font().unwrap();
        let mut lib = temp_library("search");
        let mut p = Project {
            name: "X1 YW MRP 60x40".into(),
            width: 60.,
            height: 40.,
            ..Default::default()
        };
        p.elements = vec![Element::new(
            Kind::Text,
            "Country of Origin: India",
            2.,
            2.,
            40.,
            6.,
        )];
        p.data = Some(std::sync::Arc::new(crate::data::DataSource {
            source_rows: Vec::new(),
            exact: Vec::new(),
            name: "stock.csv".into(),
            sheet: String::new(),
            headers: vec!["SKU".into()],
            rows: vec![vec!["LMX2PTPU-BL".into()]],
        }));
        let id = lib.store(&p, None, None, &font).unwrap();
        let m = lib.get(&id).unwrap();
        for q in [
            "x1 mrp", "MRP x1", "60x40", "  ", "india", "lmx2ptpu", "x1 india",
        ] {
            assert!(m.matches(q), "{q}");
        }
        for q in ["x9 mrp", "mrp zebra"] {
            assert!(!m.matches(q), "{q}");
        }
        // Older index entries without text get it on the next open.
        lib.index.templates[0].text.clear();
        lib.commit(lib.index.clone(), None).unwrap();
        let reopened = Library::open(lib.dir().to_path_buf()).unwrap();
        assert!(reopened.get(&id).unwrap().matches("india"));
    }

    #[test]
    fn stores_updates_renames_duplicates_and_deletes() {
        let font = crate::render::load_font().unwrap();
        let mut lib = temp_library("crud");
        let mut p = Project::default();
        p.name = "Price tag".into();
        let id = lib.store(&p, None, None, &font).unwrap();
        assert!(lib.thumbnail_path(&id).exists());
        assert_eq!(lib.list().len(), 1);

        p.elements.push(Element::new(Kind::Qr, "X", 1., 1., 8., 8.));
        let same = lib.store(&p, Some(&id), None, &font).unwrap();
        assert_eq!(same, id);
        let meta = lib.get(&id).unwrap().clone();
        assert_eq!((meta.revision, meta.objects), (2, 2));
        assert_eq!(lib.load(&id).unwrap().elements.len(), 2);

        lib.rename(&id, "Shelf tag", "retail").unwrap();
        assert_eq!(lib.load(&id).unwrap().name, "Shelf tag");
        let copy = lib.duplicate(&id, &font).unwrap();
        assert_ne!(copy, id);
        assert_eq!(lib.list().len(), 2);

        lib.delete(&id).unwrap();
        assert_eq!(lib.list().len(), 1);
        assert!(!lib.project_path(&id).exists());
        // The index survives a reload, tombstone included.
        let reopened = Library::open(lib.dir().to_path_buf()).unwrap();
        assert_eq!(reopened.list().len(), 1);
        assert!(reopened
            .index
            .templates
            .iter()
            .any(|m| m.id == id && m.deleted));
        let _ = std::fs::remove_dir_all(lib.dir());
    }

    #[test]
    fn importing_the_same_file_twice_updates_one_entry() {
        let font = crate::render::load_font().unwrap();
        let mut lib = temp_library("import");
        let Some(sample) = crate::fixtures::path("btw/Yellow-Yellow.btw") else {
            return;
        };
        let (ok, errors) = lib.import_files(&[sample.clone(), sample.clone()], &font);
        assert_eq!((ok, errors.len()), (2, 0));
        let list = lib.list();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].format, "btw");
        assert_eq!(list[0].revision, 1);
        assert!(lib.find_by_source(&sample).is_some());
        let _ = std::fs::remove_dir_all(lib.dir());
    }

    #[test]
    fn opening_a_file_again_never_loses_the_newer_label() {
        let font = crate::render::load_font().unwrap();
        let mut lib = temp_library("file-state");
        let path = lib.dir.join("..").join(format!("shelf-{}.lsp", std::process::id()));
        let label = |name: &str| Project { name: name.into(), ..Default::default() };
        let write = |name: &str| std::fs::write(&path, serde_json::to_vec(&label(name)).unwrap()).unwrap();

        write("v1");
        assert_eq!(lib.file_state(&path, &label("v1")), FileState::New);
        let id = lib.store(&label("v1"), None, Some(&path), &font).unwrap();
        assert_eq!(lib.file_state(&path, &label("v1")), FileState::Same(id.clone()));

        // Changed on the phone, then the old file is opened here.
        lib.apply_remote(&id, &serde_json::to_vec(&label("phone")).unwrap(), now_ms(), &font).unwrap();
        assert_eq!(lib.file_state(&path, &label("v1")), FileState::SavedIsNewer(id.clone()));
        let (ok, errors) = lib.import_files(std::slice::from_ref(&path), &font);
        assert_eq!((ok, errors.len(), lib.list().len()), (1, 0, 1));
        assert_eq!(lib.load(&id).unwrap().name, "phone");

        // The file changed too: neither may win by itself.
        write("v2");
        assert_eq!(lib.file_state(&path, &label("v2")), FileState::Differ(id.clone()));
        lib.import_files(std::slice::from_ref(&path), &font);
        assert_eq!(lib.load(&id).unwrap().name, "phone");
        assert!(lib.list().iter().any(|m| m.name == "v2 (from file)"));

        // Saved to the file from here: the same again; then only the file changes.
        lib.store(&label("v2"), Some(&id), Some(&path), &font).unwrap();
        assert_eq!(lib.file_state(&path, &label("v2")), FileState::Same(id.clone()));
        write("v3");
        assert_eq!(lib.file_state(&path, &label("v3")), FileState::Differ(id.clone()), "another label may use the same name now");
        lib.import_files(std::slice::from_ref(&path), &font);
        assert_eq!(lib.load(&id).unwrap().name, "v2", "never replaced without asking");

        // A copy saved over the file becomes its label; the saved one stays as it is.
        lib.release_source(&path, None).unwrap();
        let copy = lib.store(&label("copy"), None, Some(&path), &font).unwrap();
        assert!(copy != id && lib.load(&id).unwrap().name == "v2");
        lib.delete(&copy).unwrap();
        lib.store(&label("v2"), Some(&id), Some(&path), &font).unwrap();
        write("v3");

        // Entries from before files were tracked are compared by their contents.
        for m in &mut lib.index.templates {
            m.source_hash.clear();
        }
        lib.commit(lib.index.clone(), None).unwrap();
        assert_eq!(lib.file_state(&path, &label("v2")), FileState::Same(id.clone()));
        assert_eq!(lib.file_state(&path, &label("v3")), FileState::Differ(id));
        let _ = std::fs::remove_file(&path);
    }
}
