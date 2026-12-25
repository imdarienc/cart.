use std::path::Path;

/// Builds rcheevos, RetroAchievements' own library, and the small layer over it. Android builds
/// go without: they have no achievements.
fn main() {
    println!("cargo:rerun-if-changed=rcheevos");
    println!("cargo:rerun-if-changed=shim");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        return;
    }
    let mut build = cc::Build::new();
    build
        .include("rcheevos")
        .include("rcheevos/include")
        .include("rcheevos/src")
        .define("RC_STATIC", None)
        .define("RC_CLIENT_SUPPORTS_HASH", None)
        .define("RC_HASH_NO_ENCRYPTED", None)
        .define("RC_HASH_NO_DISC", None)
        .define("RC_HASH_NO_ZIP", None)
        .warnings(false)
        .file("shim/shim.c");
    for part in ["api", "client", "hash", "libretro", "runtime", "util"] {
        let mut files: Vec<_> = std::fs::read_dir(Path::new("rcheevos/src").join(part))
            .expect("rcheevos is missing")
            .filter_map(|e| Some(e.ok()?.path()))
            .filter(|p| p.extension().is_some_and(|e| e == "c"))
            .collect();
        files.sort();
        build.files(files);
    }
    build.compile("rcheevos");
}
