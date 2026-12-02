//! Locate libmpv for linking. Linux uses the system library (pkg-config path
//! is the default linker search path). Windows/macOS: set MPV_LIB_DIR, or we
//! try the usual Homebrew / ./mpv locations.

fn main() {
    println!("cargo:rerun-if-env-changed=MPV_LIB_DIR");
    if let Ok(dir) = std::env::var("MPV_LIB_DIR") {
        println!("cargo:rustc-link-search=native={dir}");
        return;
    }
    let target = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let candidates: &[&str] = match target.as_str() {
        "macos" => &["/opt/homebrew/lib", "/usr/local/lib"],
        "windows" => &["mpv", "libmpv"],
        _ => &[],
    };
    for c in candidates {
        let p = std::path::Path::new(c);
        if p.exists() {
            let abs = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
            println!("cargo:rustc-link-search=native={}", abs.display());
        }
    }
}
