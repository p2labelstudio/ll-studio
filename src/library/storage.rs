//! The index is the commit point. While replacing an existing project, keep
//! its previous bytes until the corresponding index revision is durable.
use super::{Index, Library, Meta};
use crate::formats;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, io::ErrorKind, path::Path};

#[derive(Serialize, Deserialize)]
struct Pending {
    id: String,
    old_index: Option<[u8; 32]>,
    new_index: [u8; 32],
    old_project: Option<[u8; 32]>,
    new_project: [u8; 32],
}

fn lock(dir: &Path) -> Result<fs::File, String> {
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(".library.lock"))
        .map_err(|e| format!("Cannot lock Templates: {e}"))?;
    for attempt in 0..=20 {
        match file.try_lock() {
            Ok(()) => break,
            Err(std::fs::TryLockError::WouldBlock) if attempt < 20 => {
                std::thread::sleep(std::time::Duration::from_millis(25))
            }
            Err(e) => return Err(format!("Cannot lock Templates. Try again shortly: {e}")),
        }
    }
    Ok(file)
}

fn read_index(dir: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::read(dir.join("index.json")) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("Cannot read the Templates index: {e}")),
    }
}

fn digest(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && !id.contains(['/', '\\', ':']) && id != "." && id != ".."
}

fn parse(bytes: &[u8]) -> Result<Index, String> {
    let index: Index =
        serde_json::from_slice(bytes).map_err(|e| format!("Damaged Templates index: {e}"))?;
    let mut seen = std::collections::HashSet::new();
    if index.version != 1
        || index
            .templates
            .iter()
            .any(|m| !valid_id(&m.id) || !seen.insert(&m.id))
    {
        return Err("Unsupported or inconsistent Templates index.".into());
    }
    Ok(index)
}

fn recover(dir: &Path, current: Option<[u8; 32]>) -> Result<(), String> {
    let path = dir.join(".pending.json");
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.to_string()),
    };
    let tx: Pending =
        serde_json::from_slice(&bytes).map_err(|_| "Incomplete Templates recovery record.")?;
    if !valid_id(&tx.id) {
        return Err("Invalid recovery record.".into());
    }
    let old = dir.join(".previous-project");
    if current == tx.old_index {
        let project = dir.join(format!("{}.lsp", tx.id));
        let on_disk = match fs::read(&project) {
            Ok(bytes) => Some(digest(&bytes)),
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(e.to_string()),
        };
        if on_disk != tx.old_project {
            if on_disk != Some(tx.new_project) {
                return Err(
                    "Label changed after the interrupted save. Both copies were preserved.".into(),
                );
            }
            if let Some(expected) = tx.old_project {
                let bytes =
                    fs::read(&old).map_err(|e| format!("Cannot restore the last label: {e}"))?;
                if digest(&bytes) != expected {
                    return Err("The backup label is damaged. Both copies were preserved.".into());
                }
                formats::write_atomic(&project, &bytes)?;
            } else {
                fs::remove_file(project).map_err(|e| e.to_string())?;
            }
        }
    } else if current != Some(tx.new_index) {
        return Err(
            "The library changed during an interrupted save. Preserve the folder for recovery."
                .into(),
        );
    }
    fs::remove_file(path).map_err(|e| e.to_string())?;
    let _ = fs::remove_file(old);
    Ok(())
}

impl Library {
    pub(super) fn read(dir: &Path) -> Result<(Index, Option<[u8; 32]>), String> {
        let _guard = lock(dir)?;
        let bytes = read_index(dir)?;
        let hash = bytes.as_deref().map(digest);
        recover(dir, hash)?;
        match bytes {
            Some(bytes) => {
                let index = parse(&bytes)?;
                let backup = dir.join("index.backup.json");
                if fs::read(&backup).ok().as_deref() != Some(bytes.as_slice()) {
                    let _ = formats::write_atomic(&backup, &bytes);
                }
                Ok((index, hash))
            }
            None => {
                for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
                    let path = entry.map_err(|e| e.to_string())?.path();
                    if path
                        .extension()
                        .is_some_and(|x| x.eq_ignore_ascii_case("lsp"))
                        || path.ends_with("index.backup.json")
                    {
                        return Err(
                            "Templates index is missing, but the folder contains saved work."
                                .into(),
                        );
                    }
                }
                Ok((
                    Index {
                        version: 1,
                        templates: Vec::new(),
                    },
                    None,
                ))
            }
        }
    }

    pub(super) fn fallback(dir: &Path) -> Index {
        let mut index = fs::read(dir.join("index.backup.json"))
            .ok()
            .and_then(|bytes| parse(&bytes).ok())
            .unwrap_or_default();
        // Preserve tombstones from a readable backup. A legacy library may
        // only have label files. Never publish or rewrite a reconstructed index.
        let known: std::collections::HashSet<_> =
            index.templates.iter().map(|m| m.id.clone()).collect();
        index.templates.retain(|m| {
            !m.deleted
                && dir
                    .join(format!("{}.lsp", m.id))
                    .symlink_metadata()
                    .is_ok_and(|m| m.is_file())
        });
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            if !entry.file_type().is_ok_and(|kind| kind.is_file()) {
                continue;
            }
            let path = entry.path();
            let Some(id) = path.file_stem().and_then(|x| x.to_str()) else {
                continue;
            };
            if path.extension().is_none_or(|ext| ext != "lsp")
                || !valid_id(id)
                || known.contains(id)
            {
                continue;
            }
            if let Ok(project) = Self::load_file(&path) {
                let mut meta = Self::metadata(id.to_owned(), &project, None, false);
                let modified = entry
                    .metadata()
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .unwrap_or_default();
                meta.modified = modified.as_secs();
                meta.created = meta.modified;
                meta.stamp = modified.as_millis() as u64;
                index.templates.push(meta);
            }
        }
        for m in &mut index.templates {
            m.cloud = false;
            m.source = None;
        }
        index
    }

    pub fn warning(&self) -> Option<&str> {
        self.warning.as_deref()
    }

    // Refuse to publish files belonging to another process's newer snapshot.
    pub fn check_current(&self) -> Result<(), String> {
        if let Some(error) = self.warning() {
            return Err(error.to_owned());
        }
        if read_index(&self.dir)?.as_deref().map(digest) != self.hash {
            return Err(
                "Templates changed in another window. Save a file copy and reopen LL Studio."
                    .into(),
            );
        }
        Ok(())
    }

    pub(super) fn put(&mut self, meta: Meta, data: Option<&[u8]>) -> Result<(), String> {
        if !valid_id(&meta.id) {
            return Err("Invalid template ID.".into());
        }
        let id = meta.id.clone();
        let mut next = self.index.clone();
        if let Some(slot) = next.templates.iter_mut().find(|m| m.id == id) {
            *slot = meta;
        } else {
            next.templates.push(meta);
        }
        self.commit(next, data.map(|bytes| (id.as_str(), bytes)))
    }

    pub(super) fn commit(
        &mut self,
        next: Index,
        project: Option<(&str, &[u8])>,
    ) -> Result<(), String> {
        let _guard = lock(&self.dir)?;
        self.check_current()?;
        recover(&self.dir, self.hash)?;
        let json = serde_json::to_vec_pretty(&next).map_err(|e| e.to_string())?;
        let hash = digest(&json);
        let index = self.dir.join("index.json");
        if let Some((id, data)) = project {
            let path = self.project_path(id);
            let old_project = match fs::read(&path) {
                Ok(bytes) => {
                    formats::write_atomic(&self.dir.join(".previous-project"), &bytes)?;
                    Some(digest(&bytes))
                }
                Err(e) if e.kind() == ErrorKind::NotFound => None,
                Err(e) => return Err(format!("Cannot back up the label: {e}")),
            };
            let tx = Pending {
                id: id.to_owned(),
                old_index: self.hash,
                new_index: hash,
                old_project,
                new_project: digest(data),
            };
            let pending = self.dir.join(".pending.json");
            formats::write_atomic(
                &pending,
                &serde_json::to_vec(&tx).map_err(|e| e.to_string())?,
            )?;
            let result = formats::write_atomic(&path, data)
                .and_then(|_| formats::write_atomic(&index, &json));
            if let Err(e) = result {
                if let Err(rollback) = recover(&self.dir, self.hash) {
                    self.warning =
                        Some(format!("Save failed. Templates needs recovery: {rollback}"));
                    return Err(format!("{e}. {rollback}"));
                }
                return Err(e);
            }
            let _ = recover(&self.dir, Some(hash));
        } else {
            formats::write_atomic(&index, &json)?;
        }
        // Commit tombstones before unlinking data. Keep the writer lock until
        // cleanup finishes so a concurrent restore cannot lose its new file.
        for (before, m) in self.index.templates.iter().zip(&next.templates) {
            if !before.deleted && m.deleted && before.id == m.id {
                let _ = fs::remove_file(self.project_path(&m.id));
                let _ = fs::remove_file(self.thumbnail_path(&m.id));
            }
        }
        self.index = next;
        self.hash = Some(hash);
        let _ = formats::write_atomic(&self.dir.join("index.backup.json"), &json);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_edit_uses_the_index_as_commit_point() {
        let dir = std::env::temp_dir().join(format!(
            "ll-recovery-{}-{}",
            std::process::id(),
            super::super::new_id()
        ));
        fs::create_dir_all(&dir).unwrap();
        let old = digest(b"old index");
        let new = digest(b"new index");
        for committed in [false, true] {
            fs::write(dir.join("t1.lsp"), b"after").unwrap();
            fs::write(dir.join(".previous-project"), b"before").unwrap();
            let tx = Pending {
                id: "t1".into(),
                old_index: Some(old),
                new_index: new,
                old_project: Some(digest(b"before")),
                new_project: digest(b"after"),
            };
            fs::write(dir.join(".pending.json"), serde_json::to_vec(&tx).unwrap()).unwrap();
            let current = Some(if committed { new } else { old });
            if !committed {
                fs::write(dir.join("t1.lsp"), b"external edit").unwrap();
                assert!(recover(&dir, current).is_err());
                assert_eq!(fs::read(dir.join("t1.lsp")).unwrap(), b"external edit");
                fs::write(dir.join("t1.lsp"), b"after").unwrap();
            }
            recover(&dir, current).unwrap();
            recover(&dir, current).unwrap();
            assert_eq!(
                fs::read_to_string(dir.join("t1.lsp")).unwrap(),
                if committed { "after" } else { "before" }
            );
        }
    }
}
