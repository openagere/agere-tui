//! Builds miniaudio for `voice` and exports `AGERE_BIN_DIR` for tests.

use std::path::Path;

fn main() {
    if std::env::var_os("CARGO_FEATURE_VOICE").is_some() {
        compile_miniaudio();
    }
    // Integration tests spawn the binaries, which belong to the `agere-tui` packages.
    let profile_dir = Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("../../..");
    println!("cargo:rustc-env=AGERE_BIN_DIR={}", profile_dir.display());
}

/// miniaudio 0.11.26 (mackron/miniaudio@877ea4a7c2601c7b0f2a44e83dfac42e6470fea6), vendored unmodified.
fn compile_miniaudio() {
    println!("cargo:rerun-if-changed=src/audio_device/miniaudio.c");
    println!("cargo:rerun-if-changed=../../vendor/miniaudio/miniaudio.h");
    let mut build = cc::Build::new();
    build
        .file("src/audio_device/miniaudio.c")
        .include("../../vendor/miniaudio")
        .warnings(false);
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        // Linked frameworks, since notarization rejects miniaudio's runtime loading on macOS.
        build.define("MA_NO_RUNTIME_LINKING", None);
        for framework in ["CoreFoundation", "CoreAudio", "AudioToolbox"] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }
    build.compile("agere_miniaudio");
}
