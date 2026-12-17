//! Links the `Merlin` executable as the React Native host's Xcode target did.
//!
//! - `libaperitif` (Chromium's allocator shim, from its framework) first, so
//!   it is the first library the executable loads (`otool -L`).
//! - `MerlinShellGetAPI` exported, since Chromium finds it with
//!   `dlsym(RTLD_DEFAULT, …)` and an executable exports nothing by default.

use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it"));

    println!("cargo:rustc-link-search=native={}", manifest.join("link").display());
    println!("cargo:rustc-link-lib=dylib=aperitif");
    println!("cargo:rerun-if-changed=link/libaperitif.tbd");

    println!("cargo:rustc-link-arg-bins=-Wl,-exported_symbol,_MerlinShellGetAPI");
    println!("cargo:rustc-link-arg-bins=-Wl,-rpath,/usr/lib/swift");
}
