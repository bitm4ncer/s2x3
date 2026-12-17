//! The samples of `tricky.bnk` need the engine's extra voices
//! (`ssx3_iop::voices`). An engine checkout without them still builds this
//! plugin: the songs without the samples.
use std::path::Path;

fn main() {
    println!("cargo::rustc-check-cfg=cfg(tricky_voices)");
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    // Two folders up by name, as cargo reads the `path` dependencies: this
    // folder may be a link into the engine's `plugins/`.
    let Some(engine) = Path::new(&dir).parent().and_then(Path::parent) else { return };
    let voices = engine.join("crates/ssx3-iop/src/voices.rs");
    println!("cargo::rerun-if-changed={}", voices.display());
    if voices.exists() {
        println!("cargo::rustc-cfg=tricky_voices");
    }
}
