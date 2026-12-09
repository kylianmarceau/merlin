//! The shell's house rules (`conventions.test.ts`), checked on every test
//! run. `DESIGN.md` explains them; this keeps them true in Rust.
//!
//! - `merlin-theme`  tokens, motion, palette: the only place for colour,
//!   size and timing literals
//! - `merlin-state`  plain state and rules; no GPUI, no platform
//! - `merlin-ui`     components built from tokens and state
//! - `merlin-macos`, `merlin-abi`  the only crates with `unsafe` or AppKit
//! - `merlin-shell`  the executable, which wires them together

use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;

/// `shell/crates`.
fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("crates/").to_path_buf()
}

struct Source {
    /// Relative to `shell/crates`, with `/`.
    path: String,
    /// Without comments or test modules: a comment may describe a rule
    /// without breaking it, and tests use literals freely.
    text: String,
}

fn rust_files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

fn strip(text: &str) -> String {
    let text = match text.find("#[cfg(test)]") {
        Some(at) => &text[..at],
        None => text,
    };
    let block = Regex::new(r"(?s)/\*.*?\*/").unwrap();
    let line = Regex::new(r"(?m)(^|[^:])//.*$").unwrap();
    line.replace_all(&block.replace_all(text, ""), "$1").into_owned()
}

/// Every source of `krate`'s `src/`.
fn sources(krate: &str) -> Vec<Source> {
    let root = crates();
    let mut files = Vec::new();
    rust_files(&root.join(krate).join("src"), &mut files);
    files.sort();
    files
        .into_iter()
        .map(|path| Source {
            path: path.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/"),
            text: strip(&fs::read_to_string(&path).unwrap()),
        })
        .collect()
}

/// The crates that draw, so must name tokens.
const COMPONENT_CRATES: &[&str] = &["merlin-ui", "merlin-shell"];

/// Lines matching `pattern` in the component crates, except `allowed` files.
fn violations(pattern: &str, allowed: &[&str]) -> Vec<String> {
    violations_in(COMPONENT_CRATES, pattern, allowed)
}

/// Lines matching `pattern` in `krates`, except `allowed` files.
fn violations_in(krates: &[&str], pattern: &str, allowed: &[&str]) -> Vec<String> {
    let pattern = Regex::new(pattern).unwrap();
    let mut found = Vec::new();
    for krate in krates {
        for source in sources(krate) {
            if allowed.contains(&source.path.as_str()) {
                continue;
            }
            for (i, line) in source.text.lines().enumerate() {
                if pattern.is_match(line) {
                    found.push(format!("{}:{}: {}", source.path, i + 1, line.trim()));
                }
            }
        }
    }
    found
}

#[test]
fn the_source_tree_is_where_these_rules_expect_it() {
    for file in
        ["merlin-theme/src/tokens.rs", "merlin-theme/src/motion.rs", "merlin-theme/src/palette.rs", "merlin-ui/src/style.rs"]
    {
        assert!(crates().join(file).is_file(), "{file} is missing");
    }
}

#[test]
fn colours_are_named_roles_and_literals_live_only_in_the_theme() {
    let literal = r"\b(rgba?|hsla?)\(\s*[0-9]|\b0x[0-9a-fA-F]{6}([0-9a-fA-F]{2})?\b|gpui::(black|white|red|green|blue|yellow|transparent_black|transparent_white)\(\)|Rgba::(new|from_hex)\(";
    assert_eq!(violations(literal, &[]), Vec::<String>::new());
}

#[test]
fn timings_and_curves_come_from_motion() {
    let raw = r"Duration::from_(millis|secs|micros|nanos|secs_f32|secs_f64)\(\s*[0-9]|cubic_bezier\(\s*[0-9]|SpringConfig\s*\{";
    assert_eq!(violations(raw, &["merlin-ui/src/motion.rs"]), Vec::<String>::new());
}

#[test]
fn components_size_space_and_set_type_only_with_tokens() {
    // A literal size (zero aside), or one of GPUI's Tailwind-style shortcuts.
    let numeric = r"\b(px|pt|rems?)\(\s*-?[0-9]*\.?[0-9]*[1-9]";
    let shortcut = r"\.(p|px|py|pt|pb|pl|pr|m|mx|my|mt|mb|ml|mr|gap|gap_x|gap_y|w|h|size|min_w|min_h|max_w|max_h|top|left|right|bottom|inset|rounded|text|border)_(0_5|[1-9][0-9]*(_5)?|xs|sm|md|lg|xl|[2-9]xl)\(\)";
    let typeface = r#"font_family\(\s*""#;
    let weight = r"FontWeight::[A-Z]|FontWeight\(\s*[0-9]";
    assert_eq!(violations(numeric, &[]), Vec::<String>::new());
    assert_eq!(violations(shortcut, &[]), Vec::<String>::new());
    assert_eq!(violations(typeface, &[]), Vec::<String>::new());
    assert_eq!(violations(weight, &["merlin-ui/src/style.rs"]), Vec::<String>::new());
}

#[test]
fn shadows_come_from_the_surfaces() {
    // Elevation tokens become shadows in one place, as Panel drew real ones.
    assert_eq!(violations(r"\bBoxShadow\s*\{", &["merlin-ui/src/surface.rs"]), Vec::<String>::new());
}

/// The workspace crates `krate` depends on, from its manifest.
fn dependencies(krate: &str) -> Vec<String> {
    let manifest = fs::read_to_string(crates().join(krate).join("Cargo.toml")).unwrap();
    let mut in_dependencies = false;
    let mut found = Vec::new();
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_dependencies = line == "[dependencies]";
            continue;
        }
        if in_dependencies && let Some(name) = line.split(['.', ' ', '=']).next().filter(|n| !n.is_empty() && !n.starts_with('#'))
        {
            found.push(name.to_owned());
        }
    }
    found
}

#[test]
fn layers_depend_only_downwards() {
    let forbidden: &[(&str, &[&str])] = &[
        ("merlin-theme", &["gpui", "merlin-state", "merlin-ui", "merlin-macos", "merlin-abi", "merlin-shell"]),
        ("merlin-state", &["gpui", "merlin-ui", "merlin-macos", "merlin-abi", "merlin-shell"]),
        ("merlin-ui", &["merlin-macos", "merlin-abi", "merlin-shell", "gpui_platform"]),
        ("merlin-protocol", &["gpui", "merlin-theme", "merlin-state", "merlin-ui", "merlin-macos", "merlin-abi", "merlin-shell"]),
    ];
    let mut found = Vec::new();
    for (krate, banned) in forbidden {
        for dependency in dependencies(krate) {
            if banned.contains(&dependency.as_str()) {
                found.push(format!("{krate} depends on {dependency}"));
            }
        }
    }
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn only_the_platform_crates_touch_appkit_or_unsafe_code() {
    let platform = ["merlin-macos", "merlin-abi"];
    let unsafe_code = Regex::new(r"\bunsafe\s*(\{|fn\b|impl\b|extern\b)").unwrap();
    let mut found = Vec::new();
    for entry in fs::read_dir(crates()).unwrap() {
        let krate = entry.unwrap().file_name().to_string_lossy().into_owned();
        if platform.contains(&krate.as_str()) || !crates().join(&krate).join("Cargo.toml").is_file() {
            continue;
        }
        for dependency in dependencies(&krate) {
            if dependency.starts_with("objc2") || dependency == "block2" || dependency == "cocoa" {
                found.push(format!("{krate} depends on {dependency}"));
            }
        }
        for source in sources(&krate) {
            for (i, line) in source.text.lines().enumerate() {
                if unsafe_code.is_match(line) {
                    found.push(format!("{}:{}: {}", source.path, i + 1, line.trim()));
                }
            }
        }
    }
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn components_act_through_the_shell_never_on_the_engine() {
    // merlin-ui can't reach the engine by its dependencies; this catches a
    // path that goes round them. The shell is where it may.
    let engine = r"\bmerlin_abi\b|\bmerlin_shell\b|\bmerlin_macos\b";
    assert_eq!(violations_in(&["merlin-ui"], engine, &[]), Vec::<String>::new());
}
