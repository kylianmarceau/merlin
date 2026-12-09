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

## Phase 1: spike

- [x] Rust startup and ABI (`merlin-abi`), hosted GPUI window per Chromium
  window (`merlin-macos`, `merlin-shell`), a tab list and an address field.
- [x] `scripts/build_gpui_shell.sh` builds the app; `scripts/assemble_react_app.py
  --shell gpui` assembles it with the engine.
- [x] Gate 1: pages draw and take input; `test_keys` 15/15, `test_hints` 7/7
  and `test_tabs` 9/9 (one hint test is flaky on both shells and passed on
  rerun); launch, idle CPU and tab switching are no worse than the
  baseline (`baseline.md`, Gate 1).

## Phase 2: foundations

- [x] `merlin-protocol`: calls, requests, validation, request IDs and
  timeouts; every `protocol.test.ts` case.
- [x] `merlin-state`: the store, omnibox, surfaces, spaces, favourites,
  tab drag, tab looks, unread counts, engines, private site preferences
  and preferences, with their tests.
- [x] `merlin-theme`: palette, site colours, glass, falcon, tokens, curves
  and springs, compared with the React values and React Native's own
  maths.
- [ ] `merlin-state`: actions, WebKit model, space manager, updates,
  imports and the rest of `lib/`.
- [x] `merlin-macos`: user defaults, SF Symbols, native pop-up menus.
- [x] `merlin-macos`: root view appearance, accessibility display options
  and their changes, haptics, the release version, panics caught at the
  input hooks. Glass is GPUI's own (Ardia's liquid glass and visual
  effect views); the drag region, outside press, file drag and swipes are
  GPUI events (`merlin-ui/src/gesture.rs`, `dismiss.rs`), with no native
  views.
- [x] `merlin-ui`: token styles, icons, press motion, buttons, dividers, key
  caps, toggle, checkbox, segmented control, pop-up button, slider,
  picture choice.
- [x] `merlin-ui`: text, panels, glass, popovers, menus, dialogs, sheets,
  tooltips, list rows, loading bar, feedback, theme scopes, gestures and a
  text field with macOS's editing keys, undo and marked text.
- [ ] `merlin-ui`: Fade (needs an alpha mask GPUI lacks; with the tabs in
  3.3), WorkspaceTint (with the window frame in 3.1).
- [ ] Text field on Japanese, Chinese and dead-key layouts, by hand.
- [x] Recovery (D6) and test hooks (D7): e2e `test_interface` 3/3 on the
  GPUI build.
- [x] Gallery (`MERLIN_GPUI_GALLERY=1`) and the Rust conventions test
  (`merlin-ui/tests/conventions.rs`); `generate_design_tokens.py` writes
  `merlin-theme/src/design.rs`.
- [ ] Gate 2's side-by-side screenshots of the gallery and the React
  components.
