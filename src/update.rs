//! App updates. Each edition publishes a manifest (`latest.json`) and its Ed25519 signature
//! (`latest.json.sig`, base64) next to the files. A build knows where to look and which key
//! signs its releases (`LL_UPDATE_URL`, `LL_UPDATE_KEY` at build time; both empty = no
//! updates). Nothing is installed unless the manifest's signature checks out and every
//! file matches its SHA-256, so a changed download server cannot push code to anyone.
use base64::Engine as _;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// This build's version (the desktop and phone engines share the library's).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct File {
    /// A plain file name (no folders): where it goes next to the app.
    pub name: String,
    pub url: String,
    pub sha256: String,
    #[serde(default)]
    pub size: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Release {
    pub version: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub published: String,
    /// Per platform ("windows-x64", "linux-x64", "android-arm64-v8a", ...): its files.
    #[serde(default)]
    pub files: BTreeMap<String, Vec<File>>,
}

impl Release {
    pub fn files_for(&self, platform: &str) -> &[File] {
        self.files.get(platform).map(Vec::as_slice).unwrap_or(&[])
    }
}

/// Where this build looks for updates, and the key its releases are signed with.
pub fn configured() -> Option<(String, String)> {
    let url = option_env!("LL_UPDATE_URL").unwrap_or("").trim();
    let key = option_env!("LL_UPDATE_KEY").unwrap_or("").trim();
    (!url.is_empty() && !key.is_empty()).then(|| (url.to_string(), key.to_string()))
}

/// The desktop platform this build runs on, as manifests name it.
pub fn platform() -> &'static str {
    if cfg!(all(windows, target_arch = "x86_64")) {
        "windows-x64"
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        "linux-x64"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "macos-arm64"
    } else {
        "other"
    }
}

/// Reads a manifest after checking its signature with `key` (base64 Ed25519 public key).
pub fn verify(manifest: &[u8], signature_b64: &str, key_b64: &str) -> Result<Release, String> {
    let b64 = base64::engine::general_purpose::STANDARD;
    let key: [u8; 32] = b64
        .decode(key_b64.trim())
        .ok()
        .and_then(|k| k.try_into().ok())
        .ok_or("This build's update key is not valid")?;
    let key = VerifyingKey::from_bytes(&key).map_err(|_| "This build's update key is not valid")?;
    let sig: [u8; 64] = b64
        .decode(signature_b64.trim())
        .ok()
        .and_then(|s| s.try_into().ok())
        .ok_or("The update's signature is missing or damaged")?;
    key.verify(manifest, &Signature::from_bytes(&sig))
        .map_err(|_| "The update is not signed by LL Studio, so it was not installed")?;
    let release: Release = serde_json::from_slice(manifest).map_err(|_| "The update information is damaged")?;
    for files in release.files.values() {
        for f in files {
            if f.name.is_empty() || f.name.contains(['/', '\\', ':']) || f.name.starts_with('.') || !f.url.starts_with("https://") {
                return Err("The update information is damaged".into());
            }
        }
    }
    Ok(release)
}

/// Whether `candidate` is a later version than `current` ("0.10.0" > "0.9.3").
pub fn newer(current: &str, candidate: &str) -> bool {
    let parse = |v: &str| -> Vec<u64> {
        v.trim().trim_start_matches('v').split(['.', '-', '+']).take(3).map(|p| p.parse().unwrap_or(0)).collect()
    };
    parse(candidate) > parse(current)
}

/// Whether downloaded bytes are the file the manifest describes.
pub fn matches(bytes: &[u8], sha256_hex: &str) -> bool {
    let digest = Sha256::digest(bytes);
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    hex.eq_ignore_ascii_case(sha256_hex.trim())
}

#[cfg(feature = "desktop")]
mod desktop {
    use super::*;
    use std::path::{Path, PathBuf};

    fn agent() -> ureq::Agent {
        let tls = ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::NativeTls)
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .build();
        ureq::Agent::config_builder()
            .tls_config(tls)
            .timeout_global(Some(std::time::Duration::from_secs(600)))
            .build()
            .into()
    }

    fn get(url: &str, limit: u64) -> Result<Vec<u8>, String> {
        let mut reply = agent().get(url).call().map_err(|e| format!("Could not reach the update server: {e}"))?;
        reply.body_mut().with_config().limit(limit).read_to_vec().map_err(|e| format!("The download stopped: {e}"))
    }

    /// The newest release for this platform, when it is newer than this build.
    pub fn check() -> Result<Option<Release>, String> {
        let Some((url, key)) = configured() else { return Ok(None) };
        let manifest = get(&url, 1024 * 1024)?;
        let sig = get(&format!("{url}.sig"), 4096)?;
        let release = verify(&manifest, &String::from_utf8_lossy(&sig), &key)?;
        Ok((newer(VERSION, &release.version) && !release.files_for(platform()).is_empty()).then_some(release))
    }

    /// Downloads and checks every file, then puts them in place next to the running app.
    /// The files they replace are kept as `<name>.old` until the next start.
    pub fn install(release: &Release) -> Result<(), String> {
        let dir = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .parent()
            .map(Path::to_path_buf)
            .ok_or("Cannot find the app's folder")?;
        let mut staged: Vec<(PathBuf, PathBuf)> = Vec::new();
        for f in release.files_for(platform()) {
            let bytes = get(&f.url, 512 * 1024 * 1024)?;
            if !matches(&bytes, &f.sha256) {
                return Err(format!("{} did not download correctly. Try again later.", f.name));
            }
            let part = dir.join(format!("{}.new", f.name));
            std::fs::write(&part, &bytes).map_err(|e| no_write(&dir, e))?;
            staged.push((part, dir.join(&f.name)));
        }
        swap(&staged)
    }

    fn no_write(dir: &Path, e: std::io::Error) -> String {
        format!("Cannot write to {} ({e}). Download the new version from p2label.com instead.", dir.display())
    }

    /// Moves each `.new` file over its target; the old one is renamed (Windows lets a running
    /// program and its loaded libraries be renamed, not overwritten). All or nothing.
    pub(super) fn swap(staged: &[(PathBuf, PathBuf)]) -> Result<(), String> {
        let mut done: Vec<(PathBuf, PathBuf)> = Vec::new();
        for (new, target) in staged {
            let old = target.with_file_name(format!("{}.old", target.file_name().unwrap_or_default().to_string_lossy()));
            let _ = std::fs::remove_file(&old);
            let had = target.exists();
            let result = (|| {
                if had {
                    std::fs::rename(target, &old)?;
                }
                std::fs::rename(new, target)
            })();
            if let Err(e) = result {
                if had && !target.exists() {
                    let _ = std::fs::rename(&old, target);
                }
                for (target, old) in done.iter().rev() {
                    let _ = std::fs::remove_file(target);
                    let _ = std::fs::rename(old, target);
                }
                for (new, _) in staged {
                    let _ = std::fs::remove_file(new);
                }
                return Err(format!("The update could not be put in place ({e}). Nothing was changed."));
            }
            done.push((target.clone(), old));
        }
        Ok(())
    }

    /// Removes what the last update replaced (the app was restarted since).
    pub fn clean_up() {
        let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) else { return };
        let Ok(entries) = std::fs::read_dir(&dir) else { return };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            // Only "<file>.old" / "<file>.new" beside that file (the app may share a folder).
            let stem = name.strip_suffix(".old").or_else(|| name.strip_suffix(".new"));
            if stem.is_some_and(|s| dir.join(s).is_file()) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }

    /// Starts the (new) app again; the caller then quits.
    pub fn restart() -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        std::process::Command::new(exe)
            .arg("--after-update")
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Could not restart: {e}"))
    }
}

#[cfg(feature = "desktop")]
pub use desktop::{check, clean_up, install, restart};

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn keys() -> (SigningKey, String) {
        let signing = SigningKey::from_bytes(&[7u8; 32]);
        let public = base64::engine::general_purpose::STANDARD.encode(signing.verifying_key().to_bytes());
        (signing, public)
    }

    fn manifest(name: &str, url: &str) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "version": "9.1.0", "notes": "Faster printing",
            "files": { "windows-x64": [{ "name": name, "url": url, "sha256": "00", "size": 1 }] }
        }))
        .unwrap()
    }

    #[test]
    fn only_a_correctly_signed_manifest_is_read() {
        let (signing, public) = keys();
        let m = manifest("LL Studio.exe", "https://dl.example.test/LL Studio.exe");
        let sig = base64::engine::general_purpose::STANDARD.encode(signing.sign(&m).to_bytes());
        let r = verify(&m, &sig, &public).unwrap();
        assert_eq!(r.version, "9.1.0");
        assert_eq!(r.files_for("windows-x64")[0].name, "LL Studio.exe");
        assert!(r.files_for("linux-x64").is_empty());

        let mut changed = m.clone();
        changed[5] ^= 1;
        assert!(verify(&changed, &sig, &public).unwrap_err().contains("not signed"));
        let other = SigningKey::from_bytes(&[8u8; 32]);
        let wrong = base64::engine::general_purpose::STANDARD.encode(other.sign(&m).to_bytes());
        assert!(verify(&m, &wrong, &public).is_err());
        assert!(verify(&m, "", &public).is_err());
    }

    #[test]
    fn manifests_signed_by_the_publishing_tool_verify() {
        // Signed by tools/release/publish.mjs's way (Node crypto, Ed25519) with the same test key.
        let m = br#"{"version":"9.1.0","files":{}}"#;
        let sig = "c2O/sSv5p9ICX36e1Wxdrc7ebMRwPOJKVGarNztI9PMc3y5WHob0Lp0UnXBoQ+Sh8+PAciaIHJwPkzNvK/dpDg==";
        let (signing, public) = keys();
        assert_eq!(public, "6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw=");
        assert_eq!(base64::engine::general_purpose::STANDARD.encode(signing.sign(m).to_bytes()), sig);
        assert_eq!(verify(m, sig, &public).unwrap().version, "9.1.0");
    }

    #[test]
    fn file_names_and_addresses_are_checked() {
        let (signing, public) = keys();
        for (name, url) in [("../evil.exe", "https://x.test/a"), ("a\\b.exe", "https://x.test/a"), ("ok.exe", "http://x.test/a")] {
            let m = manifest(name, url);
            let sig = base64::engine::general_purpose::STANDARD.encode(signing.sign(&m).to_bytes());
            assert!(verify(&m, &sig, &public).is_err(), "{name} {url}");
        }
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(newer("0.7.0", "0.8.0"));
        assert!(newer("0.9.3", "0.10.0"));
        assert!(newer("0.7.0", "v1.0.0"));
        assert!(!newer("0.7.0", "0.7.0"));
        assert!(!newer("0.8.0", "0.7.9"));
    }

    #[test]
    fn downloads_are_checked_against_their_hash() {
        let sha = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
        assert!(matches(b"hello", sha));
        assert!(matches(b"hello", &sha.to_uppercase()));
        assert!(!matches(b"hellO", sha));
    }

    #[cfg(feature = "desktop")]
    #[test]
    fn swapping_files_is_all_or_nothing() {
        let dir = std::env::temp_dir().join(format!("ll-update-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("app.exe"), "old app").unwrap();
        std::fs::write(dir.join("app.exe.new"), "new app").unwrap();
        std::fs::write(dir.join("lib.dll.new"), "new lib").unwrap();
        desktop::swap(&[(dir.join("app.exe.new"), dir.join("app.exe")), (dir.join("lib.dll.new"), dir.join("lib.dll"))]).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("app.exe")).unwrap(), "new app");
        assert_eq!(std::fs::read_to_string(dir.join("app.exe.old")).unwrap(), "old app");
        assert_eq!(std::fs::read_to_string(dir.join("lib.dll")).unwrap(), "new lib");

        // A file that cannot be put in place undoes the ones before it.
        std::fs::write(dir.join("app.exe.new"), "newer app").unwrap();
        let missing = dir.join("missing.new");
        let err = desktop::swap(&[(dir.join("app.exe.new"), dir.join("app.exe")), (missing, dir.join("other.dll"))]).unwrap_err();
        assert!(err.contains("Nothing was changed"));
        assert_eq!(std::fs::read_to_string(dir.join("app.exe")).unwrap(), "new app");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
