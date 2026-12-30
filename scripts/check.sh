#!/usr/bin/env bash
# Runs every check that works without a Chromium checkout. CI runs this same
# script (.github/workflows/check.yml), so local and CI results agree.
# Needs cargo, python3 and node (to parse the benchmark scripts), and for the
# GPUI shell full Xcode with its Metal toolchain; the patch check needs the
# network. The product build needs no Node.
set -euo pipefail
cd "$(dirname "$0")/.."

echo "==> cargo fmt --check"
cargo fmt --all -- --check

echo "==> cargo clippy (warnings are errors)"
cargo clippy --workspace --all-targets -- -D warnings

echo "==> cargo test (Rust core, bridge, C++ host harness)"
cargo test --workspace

# The GPUI shell is its own workspace with its own toolchain
# (shell/rust-toolchain.toml); its vendored GPUI isn't a member, so these
# lint and test Merlin's crates only.
echo "==> GPUI shell: cargo fmt --check"
(cd shell && cargo fmt --check)

echo "==> GPUI shell: cargo clippy (warnings are errors)"
(cd shell && cargo clippy --locked --workspace --all-targets -- -D warnings)

echo "==> GPUI shell: cargo test (state rules, theme, components, conventions)"
(cd shell && cargo test --locked --workspace)

echo "==> fuzz targets build (scripts/fuzz.sh runs them)"
cargo check --quiet --locked --manifest-path fuzz/Cargo.toml

echo "==> upstream checker and browser test runner regressions"
python3 -m unittest discover -s scripts -p 'test_browser_tools.py'

echo "==> assembly, build stamps and dSYM matching (fixtures only)"
python3 -m unittest discover -s scripts -p 'test_assembly.py'

echo "==> shipped credits name the shell's crates, GPUI and Ardia"
python3 -m unittest discover -s scripts -p 'test_shell_notices.py'

echo "==> shell vocabulary: generated copies and native code follow the table"
python3 scripts/sync_shell_headers.py --check
python3 -m unittest discover -s scripts -p 'test_shell_vocabulary.py'

echo "==> every document a tracked file points to is tracked"
python3 scripts/check_doc_links.py

echo "==> shell scripts parse"
for script in scripts/*.sh; do bash -n "$script"; done

echo "==> first-run import fixtures"
tests/import/run.sh

echo "==> page scripts parse"
for script in shell/resources/{Onboarding,Translation}/*.js; do node --check "$script"; done
scripts/check_page_scripts.py
node --check scripts/benchmark_adblock.mjs
node --check scripts/benchmark_adblock_realistic.mjs
node --check scripts/benchmark_browsers.mjs
node --check scripts/summarize_benchmarks.mjs
node --check scripts/lib/cdp.mjs
node --check scripts/lib/adblock_memory.mjs
node --check scripts/probe_adblock_youtube.mjs
node --check scripts/audit_devtools_strings.cjs

echo "==> visual identity boundaries and generated tokens"
python3 scripts/check_visual_identity.py

echo "==> bundled ad blocker integrity and provenance"
python3 -m unittest discover -s scripts -p 'test_adblock_deps.py'
python3 scripts/prepare_adblock_resources.py

echo "==> patches apply to pinned upstream files (needs network)"
scripts/verify_patches.sh  # VERIFY_PATCHES_CACHE=<dir> keeps the downloads

echo "All checks passed."
