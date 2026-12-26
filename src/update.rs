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
    if store().is_some() {
        return None;
    }
    let url = option_env!("LL_UPDATE_URL").unwrap_or("").trim();
    let key = option_env!("LL_UPDATE_KEY").unwrap_or("").trim();
    (!url.is_empty() && !key.is_empty()).then(|| (url.to_string(), key.to_string()))
}

/// The store this copy came from, when that store does the updates. Its copy of the app is
/// read-only, and the store would not know about a version installed past it.
pub fn store() -> Option<&'static str> {
    store_of(|name| std::env::var_os(name).is_some())
}

fn store_of(has: impl Fn(&str) -> bool) -> Option<&'static str> {
    if !cfg!(target_os = "linux") {
        None
    } else if has("SNAP") && has("SNAP_REVISION") {
        Some("The Snap Store")
    } else if has("FLATPAK_ID") {
        Some("Flatpak")
    } else {
        None
    }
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

    use std::fs;
    use std::io::{self, Write};

    const STAGING: &str = ".ll-studio-update";
    const RECEIPT: &str = "installed.json";
    static LAUNCH_PATH: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

    #[derive(Serialize, Deserialize)]
    struct Receipt {
        version: String,
        names: Vec<String>,
        // Only these numbered backups in STAGING belong to this completed install.
        backups: Vec<Option<String>>,
    }

    fn digest(path: &Path) -> io::Result<String> {
        let mut hash = Sha256::new();
        io::copy(&mut fs::File::open(path)?, &mut hash)?;
        Ok(format!("{:x}", hash.finalize()))
    }

    fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
        let mut file = fs::File::create_new(path)?;
        file.write_all(bytes)?;
        file.sync_all()
    }

    pub fn install(release: &Release) -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        // On Linux current_exe() follows the old binary when it is renamed.
        let _ = LAUNCH_PATH.set(exe.clone());
        install_in(&exe, release, |f| get(&f.url, 512 * 1024 * 1024))
    }

    pub(super) fn install_in(
        exe: &Path, release: &Release, download: impl Fn(&File) -> Result<Vec<u8>, String>,
    ) -> Result<(), String> {
        let dir = exe.parent().ok_or("Cannot find the app's folder")?;
        let files = release.files_for(platform());
        let mut names = std::collections::HashSet::new();
        for f in files {
            if f.name.is_empty() || f.name.starts_with('.') || f.name.contains(['/', '\\', ':'])
                || !names.insert(f.name.to_ascii_lowercase())
            {
                return Err("The update information is damaged".into());
            }
        }
        if !files.iter().any(|f| dir.join(&f.name) == exe) {
            return Err("The update does not match this app's file name. Download it separately.".into());
        }
        let stage = dir.join(STAGING);
        // Exclusive creation also prevents two updaters sharing a transaction. Never
        // reclaim a directory left by an interrupted swap: it may hold the only copy.
        fs::create_dir(&stage).map_err(|e| {
            format!("Cannot create {} ({e}). Keep any recovery files and install in a separate folder.", stage.display())
        })?;
        let mut installed = 0;
        let mut receipt = Receipt { version: release.version.clone(), names: files.iter().map(|f| f.name.clone()).collect(), backups: Vec::new() };
        let mut apply = || -> Result<(), String> {
            for (i, f) in files.iter().enumerate() {
                let bytes = download(f)?;
                if !matches(&bytes, &f.sha256) {
                    return Err(format!("{} did not download correctly. Try again later.", f.name));
                }
                let part = stage.join(format!("new-{i}"));
                write_new(&part, &bytes).map_err(|e| e.to_string())?;
                let target = dir.join(&f.name);
                let backup = match target.symlink_metadata() {
                    Ok(meta) if meta.is_file() => {
                        #[cfg(unix)]
                        if target == exe {
                            use std::os::unix::fs::PermissionsExt;
                            let mode = meta.permissions().mode() & 0o777;
                            fs::set_permissions(&part, fs::Permissions::from_mode(mode)).map_err(|e| e.to_string())?;
                        }
                        Some(digest(&target).map_err(|e| e.to_string())?)
                    }
                    Err(e) if e.kind() == io::ErrorKind::NotFound && target != exe => None,
                    _ => return Err(format!("Cannot safely replace {}", target.display())),
                };
                receipt.backups.push(backup);
            }
            let bytes = serde_json::to_vec(&receipt).map_err(|e| e.to_string())?;
            write_new(&stage.join("pending.json"), &bytes).map_err(|e| e.to_string())?;
            for (i, f) in files.iter().enumerate() {
                let target = dir.join(&f.name);
                if receipt.backups[i].is_some() {
                    // Windows permits renaming the running executable but not replacing it.
                    #[cfg(windows)]
                    fs::rename(&target, stage.join(format!("old-{i}"))).map_err(|e| e.to_string())?;
                    #[cfg(not(windows))]
                    fs::hard_link(&target, stage.join(format!("old-{i}"))).map_err(|e| e.to_string())?;
                } else if target.try_exists().map_err(|e| e.to_string())? {
                    return Err(format!("{} appeared during the update", target.display()));
                }
                #[cfg(windows)]
                if receipt.backups[i].is_some() {
                    installed = i + 1;
                }
                if let Err(e) = fs::rename(stage.join(format!("new-{i}")), target) {
                    #[cfg(not(windows))]
                    let _ = fs::remove_file(stage.join(format!("old-{i}")));
                    return Err(e.to_string());
                }
                installed = i + 1;
            }
            fs::rename(stage.join("pending.json"), stage.join(RECEIPT)).map_err(|e| e.to_string())
        };
        if let Err(error) = apply() {
            let mut failures = Vec::new();
            for i in (0..installed).rev() {
                let target = dir.join(&files[i].name);
                let old = stage.join(format!("old-{i}"));
                let restored = if receipt.backups[i].is_some() {
                    fs::rename(&old, &target)
                } else {
                    fs::remove_file(&target)
                };
                if let Err(e) = restored {
                    if receipt.backups[i].is_some() || e.kind() != io::ErrorKind::NotFound {
                        failures.push(format!("{} ({e})", target.display()));
                    }
                }
            }
            if !failures.is_empty() {
                return Err(format!("Update failed ({error}). Could not restore {}. Recovery files: {}",
                    failures.join(", "), stage.display()));
            }
            for i in 0..files.len() {
                let _ = fs::remove_file(stage.join(format!("new-{i}")));
            }
            let _ = fs::remove_file(stage.join("pending.json"));
            let _ = fs::remove_dir(&stage);
            return Err(format!("Update failed ({error}). The previous installation is unchanged."));
        }
        Ok(())
    }

    /// Windows' list of installed apps, and winget with it, shows the version the installer
    /// wrote there. The app updates itself, so it keeps that number right.
    #[cfg(windows)]
    pub fn tell_windows() {
        for id in INSTALLER_IDS {
            let key = format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{id}_is1");
            let Some(folder) = registry::read(&key, "InstallLocation") else { continue };
            let here = std::env::current_exe().ok().and_then(|exe| exe.parent()?.canonicalize().ok());
            if here.is_none() || here != Path::new(&folder).canonicalize().ok() {
                continue;
            }
            if registry::read(&key, "DisplayVersion").as_deref() != Some(VERSION) {
                registry::write(&key, "DisplayVersion", VERSION);
            }
        }
    }

    /// `AppId` of each edition in packaging/windows/installer.iss.
    #[cfg(windows)]
    pub(super) const INSTALLER_IDS: [&str; 2] = ["LLStudio", "LLStudioCommunity"];

    /// Text values under HKEY_CURRENT_USER.
    #[cfg(windows)]
    pub(super) mod registry {
        #[link(name = "advapi32")]
        unsafe extern "system" {
            fn RegGetValueW(key: isize, sub: *const u16, name: *const u16, flags: u32, kind: *mut u32, data: *mut u16, bytes: *mut u32) -> i32;
            fn RegSetKeyValueW(key: isize, sub: *const u16, name: *const u16, kind: u32, data: *const u16, bytes: u32) -> i32;
        }
        const CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
        const TEXT: u32 = 2; // RRF_RT_REG_SZ
        const REG_SZ: u32 = 1;

        fn wide(s: &str) -> Vec<u16> {
            s.encode_utf16().chain([0]).collect()
        }

        pub fn read(key: &str, name: &str) -> Option<String> {
            let (key, name) = (wide(key), wide(name));
            let mut text = [0u16; 1024];
            let mut bytes = std::mem::size_of_val(&text) as u32;
            // SAFETY: both names end in 0, and `bytes` is the size of the buffer that is written.
            let found = unsafe { RegGetValueW(CURRENT_USER, key.as_ptr(), name.as_ptr(), TEXT, std::ptr::null_mut(), text.as_mut_ptr(), &mut bytes) } == 0;
            let end = text.iter().position(|c| *c == 0)?;
            found.then(|| String::from_utf16_lossy(&text[..end]))
        }

        pub fn write(key: &str, name: &str, value: &str) -> bool {
            let (key, name, value) = (wide(key), wide(name), wide(value));
            // SAFETY: the names and the value end in 0, and the size is the value's, in bytes.
            unsafe { RegSetKeyValueW(CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, value.as_ptr(), std::mem::size_of_val(&value[..]) as u32) == 0 }
        }
    }

    /// Never scan the app's neighbours for .old or .new files. They may be user backups.
    pub fn clean_up() {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let _ = clean_up_in(dir);
            }
        }
    }

    pub(super) fn clean_up_in(dir: &Path) -> io::Result<()> {
        let stage = dir.join(STAGING);
        if !stage.symlink_metadata()?.is_dir() {
            return Ok(());
        }
        let path = stage.join(RECEIPT);
        let receipt: Receipt = serde_json::from_slice(&fs::read(&path)?)?;
        if receipt.version != VERSION || receipt.names.len() != receipt.backups.len() {
            return Ok(());
        }
        for (i, hash) in receipt.backups.iter().enumerate() {
            let Some(hash) = hash else { continue };
            let backup = stage.join(format!("old-{i}"));
            if backup.try_exists()? {
                if !backup.symlink_metadata()?.is_file() || digest(&backup)? != *hash {
                    return Ok(());
                }
                fs::remove_file(backup)?;
            }
        }
        fs::remove_file(path)?;
        fs::remove_dir(stage)
    }

    /// Starts the (new) app again; the caller then quits.
    pub fn restart() -> Result<(), String> {
        let exe = LAUNCH_PATH.get().ok_or("No installed update to restart")?;
        std::process::Command::new(exe)
            .arg("--after-update")
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Could not restart: {e}"))
    }
}

#[cfg(feature = "desktop")]
pub use desktop::{check, clean_up, install, restart};
#[cfg(all(feature = "desktop", windows))]
pub use desktop::tell_windows;

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn a_store_updates_its_own_copies() {
        let from = |vars: &[&str]| store_of(|name| vars.contains(&name));
        let linux = |store| cfg!(target_os = "linux").then_some(store);
        assert_eq!(from(&["SNAP", "SNAP_REVISION"]), linux("The Snap Store"));
        assert_eq!(from(&["FLATPAK_ID"]), linux("Flatpak"));
        // SNAP alone can be anything a person has set.
        assert_eq!(from(&["SNAP"]), None);
        assert_eq!(from(&[]), None);
    }

    #[test]
    #[cfg(all(feature = "desktop", windows))]
    fn the_installer_uses_the_ids_the_app_looks_for() {
        let script = include_str!("../packaging/windows/installer.iss");
        for id in desktop::INSTALLER_IDS {
            assert!(script.contains(&format!("#define Id \"{id}\"")), "{id}");
        }
    }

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
    mod installation {
        use super::*;
        use std::fs;

        fn fixture(case: &str) -> (std::path::PathBuf, Release) {
            let dir = std::env::temp_dir().join(format!("ll-update-{case}-{}", std::process::id()));
            fs::create_dir(&dir).unwrap();
            for name in ["app.exe", "app.exe.old", "app.exe.new", "inventory.csv", "inventory.csv.old", "inventory.csv.new"] {
                fs::write(dir.join(name), name).unwrap();
            }
            let files = ["app.exe", "lib.dll", "extra.dll"].into_iter().map(|name| File {
                name: name.into(), url: String::new(), size: 5,
                sha256: "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824".into(),
            }).collect();
            (dir, Release { files: BTreeMap::from([(platform().to_owned(), files)]),
                version: VERSION.into(), notes: String::new(), published: String::new() })
        }

        fn check_neighbours(dir: &std::path::Path) {
            for name in ["app.exe.old", "app.exe.new", "inventory.csv", "inventory.csv.old", "inventory.csv.new"] {
                assert_eq!(fs::read_to_string(dir.join(name)).unwrap(), name);
            }
        }

        #[test]
        fn startup_and_install_preserve_unrelated_files() {
            let (dir, release) = fixture("complete");
            let exe = dir.join("app.exe");
            let _ = desktop::clean_up_in(&dir);
            check_neighbours(&dir);
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&exe, fs::Permissions::from_mode(0o751)).unwrap();
            }
            desktop::install_in(&exe, &release, |_| Ok(b"hello".to_vec())).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                assert_eq!(exe.metadata().unwrap().permissions().mode() & 0o777, 0o751);
            }
            let stage = dir.join(".ll-studio-update");
            assert_eq!(fs::read_to_string(stage.join("old-0")).unwrap(), "app.exe");
            assert_eq!(fs::read_to_string(&exe).unwrap(), "hello");
            assert_eq!(fs::read_to_string(dir.join("lib.dll")).unwrap(), "hello");
            desktop::clean_up_in(&dir).unwrap();
            assert!(!stage.exists());
            check_neighbours(&dir);
            fs::remove_dir_all(dir).unwrap();
        }

        #[test]
        fn failed_swap_restores_old_and_removes_new_targets() {
            let (dir, release) = fixture("rollback");
            let stage = dir.join(".ll-studio-update");
            fs::write(dir.join("extra.dll"), "original").unwrap();
            let err = desktop::install_in(&dir.join("app.exe"), &release, |f| {
                if f.name == "extra.dll" {
                    fs::remove_file(stage.join("new-1")).unwrap();
                }
                Ok(b"hello".to_vec())
            }).unwrap_err();
            assert!(err.contains("unchanged"), "{err}");
            assert_eq!(fs::read_to_string(dir.join("app.exe")).unwrap(), "app.exe");
            assert!(!dir.join("lib.dll").exists());
            assert!(!stage.exists());
            check_neighbours(&dir);
            fs::remove_dir_all(dir).unwrap();
        }

        #[test]
        fn bad_download_and_unfinished_install_are_safe() {
            let (dir, release) = fixture("interrupted");
            let exe = dir.join("app.exe");
            let stage = dir.join(".ll-studio-update");
            assert!(desktop::install_in(&exe, &release, |_| Ok(vec![0])).is_err());
            assert!(!stage.exists());
            fs::create_dir(&stage).unwrap();
            fs::write(stage.join("old-0"), "recovery").unwrap();
            assert!(desktop::install_in(&exe, &release, |_| Ok(b"hello".to_vec())).is_err());
            let _ = desktop::clean_up_in(&dir);
            assert_eq!(fs::read_to_string(stage.join("old-0")).unwrap(), "recovery");
            check_neighbours(&dir);
            fs::remove_dir_all(dir).unwrap();
        }
    }
}
