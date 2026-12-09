//! Links the `Merlin` executable as the React Native host's Xcode target did.
//!
//! - `libaperitif` (Chromium's allocator shim, from its framework) first, so
//!   it is the first library the executable loads (`otool -L`).
//! - The MerlinNative library: the Swift the port keeps (plan, D8), compiled
//!   from its sources with `swiftc`.
//! - `MerlinShellGetAPI` exported, since Chromium finds it with
//!   `dlsym(RTLD_DEFAULT, …)` and an executable exports nothing by default.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The Swift compiled into MerlinNative, relative to the repository root.
const NATIVE_SOURCES: &[&str] = &["packages/shell/macos/ShellUpdate.swift"];

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let repo = manifest.join("../../..").canonicalize().expect("the repository");
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets it"));

    println!("cargo:rustc-link-search=native={}", manifest.join("link").display());
    println!("cargo:rustc-link-lib=dylib=aperitif");
    println!("cargo:rerun-if-changed=link/libaperitif.tbd");

    build_native(&repo, &out);

    println!("cargo:rustc-link-arg-bins=-Wl,-exported_symbol,_MerlinShellGetAPI");
    println!("cargo:rustc-link-arg-bins=-Wl,-rpath,/usr/lib/swift");
}

fn build_native(repo: &Path, out: &Path) {
    let sources: Vec<PathBuf> = NATIVE_SOURCES.iter().map(|source| repo.join(source)).collect();
    for source in &sources {
        println!("cargo:rerun-if-changed={}", source.display());
    }
    let target = std::env::var("MACOSX_DEPLOYMENT_TARGET").unwrap_or_else(|_| "14.0".into());
    let library = out.join("libMerlinNative.a");
    let profile = std::env::var("PROFILE").unwrap_or_default();
    let status = Command::new("xcrun")
        .args(["swiftc", "-parse-as-library", "-emit-library", "-static"])
        .args(["-module-name", "MerlinNative"])
        .args(["-target", &format!("arm64-apple-macos{target}")])
        .arg(if profile == "release" { "-O" } else { "-Onone" })
        .arg("-o")
        .arg(&library)
        .args(&sources)
        .status()
        .expect("xcrun swiftc runs (full Xcode is required)");
    assert!(status.success(), "the MerlinNative Swift library didn't compile");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=MerlinNative");
    let sdk = Command::new("xcrun")
        .args(["--sdk", "macosx", "--show-sdk-path"])
        .output()
        .expect("xcrun finds the macOS SDK");
    let sdk = String::from_utf8_lossy(&sdk.stdout).trim().to_owned();
    println!("cargo:rustc-link-search=native={sdk}/usr/lib/swift");
}
