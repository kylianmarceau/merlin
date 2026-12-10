//! Builds libMerlinNative.a, the Swift the GPUI shell keeps ("The Swift that stays" in
//! docs/gpui/README.md): WebKit's pages from packages/webkit/macos, the
//! first-run film and setup's macOS side from packages/shell/macos and
//! packages/engine/macos, and the C interface in
//! shell/native. Linked whole, so Chromium finds its
//! Objective-C classes (MerlinWebKitData) by name.

use std::path::{Path, PathBuf};
use std::process::Command;

const SOURCES: [&str; 13] = [
    "../../../packages/webkit/macos/WebKitPages.swift",
    "../../../packages/webkit/macos/WebKitPictureInPicture.swift",
    "../../../packages/webkit/macos/WebKitIconCache.swift",
    "../../native/WebKitBridge.swift",
    "../../../packages/shell/macos/WelcomeFilmView.swift",
    "../../../packages/shell/macos/FlightCanvas.swift",
    "../../../packages/shell/macos/FlightRenderer.swift",
    "../../native/FilmBridge.swift",
    "../../../packages/shell/macos/SetupSystem.swift",
    "../../../packages/engine/macos/SetupImport.swift",
    "../../native/SetupBridge.swift",
    "../../../packages/shell/macos/ShellUpdate.swift",
    "../../native/UpdateBridge.swift",
];

/// The oldest macOS Merlin runs on (`LSMinimumSystemVersion`).
const MACOS: &str = "14.0";

fn xcrun(args: &[&str]) -> String {
    let output = Command::new("xcrun").args(args).output().expect("xcrun runs");
    assert!(output.status.success(), "xcrun {args:?} failed: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).expect("xcrun prints UTF-8").trim().to_owned()
}

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("Cargo sets the manifest folder"));
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("Cargo sets the output folder"));
    let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        Ok("x86_64") => "x86_64",
        other => panic!("no Swift target for {other:?}"),
    };
    let release = std::env::var("PROFILE").as_deref() == Ok("release");
    let sources: Vec<PathBuf> = SOURCES.iter().map(|s| manifest.join(s)).collect();
    for source in &sources {
        println!("cargo:rerun-if-changed={}", source.display());
    }
    println!("cargo:rerun-if-changed=build.rs");

    let library = out.join("libMerlinNative.a");
    let mut swiftc = Command::new("xcrun");
    swiftc
        .args(["swiftc", "-parse-as-library", "-emit-library", "-static", "-module-name", "MerlinNative"])
        .args(["-target", &format!("{arch}-apple-macos{MACOS}")])
        .arg(if release { "-O" } else { "-Onone" })
        .arg("-g")
        .arg("-module-cache-path")
        .arg(out.join("swift-cache"))
        .args(&sources)
        .arg("-o")
        .arg(&library);
    let status = swiftc.status().expect("swiftc runs");
    assert!(status.success(), "swiftc failed to build libMerlinNative.a");

    // Whole, for the classes Chromium looks up by name. (A link argument
    // would reach only this crate's own targets, not the shell's binary.)
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static:+whole-archive=MerlinNative");
    // The Swift runtime is part of macOS (its libraries name their full
    // paths); the compatibility libraries the archive's objects ask for come
    // with the toolchain.
    let sdk = xcrun(&["--sdk", "macosx", "--show-sdk-path"]);
    let swiftc_path = xcrun(&["--find", "swiftc"]);
    let toolchain = Path::new(&swiftc_path).parent().and_then(Path::parent).expect("swiftc is in a toolchain's bin");
    println!("cargo:rustc-link-search=native={sdk}/usr/lib/swift");
    println!("cargo:rustc-link-search=native={}", toolchain.join("lib/swift/macosx").display());
    for framework in [
        "WebKit",
        "CryptoKit",
        "AppKit",
        "Foundation",
        "Metal",
        "MetalKit",
        "AVFoundation",
        "CoreMedia",
        "QuartzCore",
        "Security",
    ] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
    // SetupImport reads other browsers' databases and Safari's compressed tabs.
    println!("cargo:rustc-link-lib=sqlite3");
    println!("cargo:rustc-link-lib=compression");
}
