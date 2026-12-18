//! Puts the app icon into LL Studio.exe, so Explorer, shortcuts and a pinned taskbar
//! button show it even while the app is closed.
fn main() {
    // Only the three public browser SDK settings belong in the native apps.
    // Don't embed the env file or write its contents to the build log.
    let path = "website/.env.production";
    println!("cargo:rerun-if-changed={path}");
    let source = std::fs::read_to_string(path).unwrap_or_default();
    let setting = |name: &str| {
        source
            .lines()
            .filter_map(|s| s.split_once('='))
            .find(|(key, _)| key.trim() == name)
            .map(|(_, value)| value.trim().trim_matches(['"', '\'']))
            .unwrap_or("")
    };
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(
        out.join("tracker.rs"),
        format!(
            "({:?}, {:?}, {:?})",
            setting("NEXT_PUBLIC_TRACKER_URL"),
            setting("NEXT_PUBLIC_TRACKER_PROJECT"),
            setting("NEXT_PUBLIC_TRACKER_KEY")
        ),
    )
    .expect("write app analytics configuration");
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/app-icon.ico");
    let windows = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows");
    let app = std::env::var("CARGO_FEATURE_DESKTOP").is_ok();
    if windows && app {
        embed_resource::compile("assets/app.rc", embed_resource::NONE)
            .manifest_optional()
            .expect("could not embed the app icon (windres is needed with the GNU toolchain)");
    }
}
