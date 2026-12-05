//! Puts the app icon into LL Studio.exe, so Explorer, shortcuts and a pinned taskbar
//! button show it even while the app is closed.
fn main() {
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
