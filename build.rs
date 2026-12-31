use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=src/capture.m");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "macos" {
        return;
    }
    // Type-check the portable Rust code on non-Apple hosts without linking Apple's SDK.
    if !cfg!(target_os = "macos") {
        return;
    }
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => "arm64",
        "x86_64" => "x86_64",
        _ => panic!("Architektur nicht unterstützt"),
    };
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("capture.o");
    assert!(Command::new("xcrun")
        .args([
            "--sdk",
            "macosx",
            "clang",
            "-arch",
            arch,
            "-mmacosx-version-min=13.0",
            "-O2",
            "-fobjc-arc",
            "-fblocks",
            "-c",
            "src/capture.m",
            "-o"
        ])
        .arg(&out)
        .status()
        .expect("Xcode Command Line Tools fehlen")
        .success());
    println!("cargo:rustc-link-arg={}", out.display());
    for name in [
        "Foundation",
        "AppKit",
        "CoreFoundation",
        "CoreGraphics",
        "ScreenCaptureKit",
        "CoreMedia",
        "CoreVideo",
    ] {
        println!("cargo:rustc-link-lib=framework={name}");
    }
    println!("cargo:rustc-link-lib=objc");
}
