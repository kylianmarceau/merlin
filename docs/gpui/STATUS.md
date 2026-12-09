# GPUI port: status

Phases and gates of the port plan, as done on `gpui-shell`.

## Phase 0: preparation

- [x] `gpui-shell` branch.
- [x] `shell/` Cargo workspace with pinned toolchain.
- [x] GPUI vendored in `shell/third_party/gpui`, builds alone with its Metal
  shaders; origin in `docs/UPSTREAM.md`, licence in `NOTICE`.
- [x] `scripts/sync_shell_headers.py` generates
  `shell/crates/merlin-protocol/src/vocabulary.rs`; `--check` and
  `scripts/test_shell_vocabulary.py` cover it.
- [x] `shell` is in `SHELL_SOURCES` (`scripts/lib/source_state.py`).
- [x] Baseline recorded (`baseline.md`), with the caveat that it was on
  battery; gates measure both shells back to back.

### Deviation: the root workspace's `exclude`

The plan adds `"shell"` to the root `Cargo.toml`'s `exclude`. Cargo doesn't
need it: `shell/Cargo.toml` is a workspace root of its own, so the root
workspace never claims the shell's crates (`cargo metadata` and `cargo
check --workspace` at the root are unchanged with `shell/` present). The
root `Cargo.toml` is an engine source (`ENGINE_SOURCES`), so editing it
would mark the existing engine build stale and stop assembly and the e2e
runner from using it until the maintainer rebuilds Chromium. The `exclude`
goes into phase 7's engine-change batch instead.
