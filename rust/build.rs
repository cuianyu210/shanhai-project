// Reproducible diagnostic fingerprint of production source, not a timestamp or a user identity.
use std::{fs, path::Path};
fn visit(path: &Path, hash: &mut u64) {
    println!("cargo:rerun-if-changed={}", path.display());
    if path.is_dir() {
        let mut entries: Vec<_> = fs::read_dir(path)
            .expect("read source directory")
            .map(|e| e.expect("source entry").path())
            .collect();
        entries.sort();
        for entry in entries {
            visit(&entry, hash);
        }
    } else if path.is_file() {
        for b in path
            .to_string_lossy()
            .as_bytes()
            .iter()
            .copied()
            .chain(fs::read(path).expect("read source bytes"))
        {
            *hash = (*hash ^ b as u64).wrapping_mul(0x100000001b3);
        }
    }
}
fn main() {
    println!("cargo:rustc-check-cfg=cfg(packed_catalog)");
    println!("cargo:rerun-if-env-changed=SHANHAI_PACKED_CATALOG_SHA256");
    if let Ok(digest) = std::env::var("SHANHAI_PACKED_CATALOG_SHA256") {
        assert!(digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()));
        println!("cargo:rustc-cfg=packed_catalog");
        println!(
            "cargo:rustc-env=PACKED_CATALOG_SHA256={}",
            digest.to_lowercase()
        );
    }
    let mut hash = 0xcbf29ce484222325u64;
    for path in [
        "src",
        "Cargo.toml",
        "Cargo.lock",
        "../images/creatures/manifest.json",
        "../content",
    ] {
        visit(Path::new(path), &mut hash);
    }
    println!("cargo:rustc-env=SHANHAI_BUILD_ID={hash:016x}");
}
