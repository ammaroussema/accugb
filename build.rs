// COMMENT-MARKER: explain the Windows icon resource embedding and why it is Windows-only.
fn main() {
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/accugb.ico");
        res.compile().unwrap();
    }
    #[cfg(feature = "ra")]
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() != Ok("wasm32") {
        build_rcheevos();
    }
}

#[cfg(feature = "ra")]
fn build_rcheevos() {
    let src_dir = std::path::Path::new("third_party/rcheevos/src");
    let mut sources = Vec::new();
    collect_c_sources(src_dir, &mut sources);
    sources.retain(|p| p.file_name().map_or(true, |n| n != "rc_libretro.c"));
    let mut build = cc::Build::new();
    build
        .warnings(false)
        .define("RC_CLIENT_SUPPORTS_HASH", "1")
        .include("third_party/rcheevos/include")
        .files(&sources);
    #[cfg(windows)]
    build.define("RC_CLIENT_SUPPORTS_RAINTEGRATION", "1");
    build.compile("rcheevos");
    println!("cargo:rerun-if-changed=third_party/rcheevos");
}

#[cfg(feature = "ra")]
fn collect_c_sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_c_sources(&path, out);
        } else if path.extension().map_or(false, |ext| ext == "c") {
            out.push(path);
        }
    }
}
