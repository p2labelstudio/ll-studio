//! Where LL Studio keeps things on each system.
use std::path::PathBuf;

fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

/// The per-user folder for application data: `%LOCALAPPDATA%` on Windows,
/// `~/Library/Application Support` on macOS, `$XDG_DATA_HOME` or `~/.local/share` on
/// Linux. Callers add "Label Studio". None only when the system says nothing at all.
pub fn local_data() -> Option<PathBuf> {
    if cfg!(windows) {
        return std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    }
    if cfg!(target_os = "macos") {
        return home().map(|h| h.join("Library").join("Application Support"));
    }
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| home().map(|h| h.join(".local").join("share")))
}

/// `local_data()`, or the temporary folder as a last resort.
pub fn local_data_or_temp() -> PathBuf {
    local_data().unwrap_or_else(std::env::temp_dir)
}

/// The name this app has as a Snap, when it is one: its sandbox asks for permissions by name.
pub fn snap() -> Option<String> {
    std::env::var_os("SNAP")?;
    std::env::var("SNAP_INSTANCE_NAME").ok()
}

/// The user's Documents folder (the template library lives there).
pub fn documents() -> PathBuf {
    if !cfg!(windows) {
        // Linux desktops may name it in the user's language (xdg-user-dirs).
        if let Some(dir) = std::env::var_os("XDG_DOCUMENTS_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
        {
            return dir;
        }
    }
    home().unwrap_or_else(std::env::temp_dir).join("Documents")
}

/// Folders with fonts installed on this system (searched recursively).
pub fn system_font_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if cfg!(windows) {
        dirs.push(
            PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:/Windows".into()))
                .join("Fonts"),
        );
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            dirs.push(PathBuf::from(local).join("Microsoft/Windows/Fonts"));
        }
    } else if cfg!(target_os = "macos") {
        dirs.extend(["/System/Library/Fonts", "/Library/Fonts"].map(PathBuf::from));
        if let Some(h) = home() {
            dirs.push(h.join("Library/Fonts"));
        }
    } else {
        dirs.extend(["/usr/share/fonts", "/usr/local/share/fonts"].map(PathBuf::from));
        if let Some(h) = home() {
            dirs.push(h.join(".local/share/fonts"));
            dirs.push(h.join(".fonts"));
        }
    }
    dirs
}

/// Opens a folder in the system's file manager.
pub fn show_folder(dir: &std::path::Path) {
    let program = match () {
        _ if cfg!(windows) => "explorer",
        _ if cfg!(target_os = "macos") => "open",
        _ => "xdg-open",
    };
    if let Err(e) = std::process::Command::new(program).arg(dir).spawn() {
        eprintln!("Could not open {}: {e}", dir.display());
    }
}
