//! The label files tests and the benchmark use. Real customer-style samples (BarTender
//! documents with their reference output, a Weida batch) are not in the public
//! repository: they live in the private one (`private/tests/fixtures`) or wherever
//! `LL_FIXTURES` points. Tests that need one say they were skipped when it is missing.
use std::path::PathBuf;

/// The folder holding `btw/`, `btw-reference/` and `wdfx/`, if this checkout has one.
pub fn dir() -> Option<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    std::env::var_os("LL_FIXTURES")
        .map(PathBuf::from)
        .into_iter()
        .chain([root.join("private/tests/fixtures"), root.join("tests/fixtures")])
        .find(|d| d.join("btw").is_dir())
}

/// One sample by its path inside the fixtures folder, if present.
pub fn path(rel: &str) -> Option<PathBuf> {
    let p = dir()?.join(rel);
    if p.exists() {
        Some(p)
    } else {
        eprintln!("skipped: the sample {rel} is not in this checkout (see src/fixtures.rs)");
        None
    }
}
