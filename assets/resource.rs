/// Writes the Windows resources of `LL Studio.exe` into the build folder: the icon Explorer,
/// the taskbar (also when pinned and closed) and shortcuts show, and the name and version the
/// task manager and the file's properties show. Each edition's build.rs includes this file.
fn windows_resource(icon: &std::path::Path, name: &str) -> std::path::PathBuf {
    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    let numbers = format!("{},0", version.split('-').next().unwrap().replace('.', ","));
    let icon = icon.canonicalize().expect("the app icon").display().to_string();
    let icon = icon.trim_start_matches(r"\\?\").replace('\\', "/");
    let text = format!(
        r#"1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {numbers}
PRODUCTVERSION {numbers}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "P2Label"
      VALUE "FileDescription", "{name}"
      VALUE "FileVersion", "{version}"
      VALUE "OriginalFilename", "LL Studio.exe"
      VALUE "ProductName", "{name}"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    let path = std::path::Path::new(&std::env::var_os("OUT_DIR").unwrap()).join("app.rc");
    std::fs::write(&path, text).expect("write the Windows resources");
    path
}
