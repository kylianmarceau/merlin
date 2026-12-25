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
- [x] `scripts/build_gpui_shell.sh` builds the app; `scripts/assemble_app.py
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
- [x] `merlin-state`: the WebKit model, updates, bookmark export and
  import, the media player, formatting, security badges, prompts, clear
  data, icons and tab groups.
- [x] `merlin-state`: the space manager.
- [x] `merlin-state`: the rest of `actions.ts`, as the features that need
  it are ported. Every feature in [PARITY.md](PARITY.md) is ported, so no
  action is left waiting on one.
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
- [x] `merlin-ui`: Fade (`fade.rs`): GPUI has no alpha mask, so the line
  is shaped and its last glyphs drawn more and more transparent, which
  holds over glass; the media player's lines and the gallery use it.
  WorkspaceTint came with the window frame in 3.1.
- [x] Text field on Japanese, Chinese and dead-key layouts, by hand: the
  maintainer checked them on 0.6.0 on 2026-12-17 and found nothing wrong.
- [x] Recovery (D6) and test hooks (D7): e2e `test_interface` 3/3 on the
  GPUI build.
- [x] Gallery (`MERLIN_GPUI_GALLERY=1`) and the Rust conventions test
  (`merlin-ui/tests/conventions.rs`); `generate_design_tokens.py` writes
  `merlin-theme/src/design.rs`.
- [x] Gate 2's side-by-side screenshots of the gallery and the React
  components. React has no gallery of its own, so its components were
  captured where it draws them: the window (sidebar, toolbar) and
  Settings' General, Privacy, Appearance and Performance sections, at
  1280×900 in light and dark, against the same GPUI screens. The pass
  fixed the window buttons' and toolbar's height (the first window
  facts arrived late), the sidebar's inset and header room, the Settings
  pane's fill, FormRow text set in by an idle glow, the Appearance
  galleries' stretched tiles and rule, and the app icon in About and
  the update row. What's left is about a point at the page card's edge,
  from how each shell strokes its hairline.

## Phase 3: features

- [x] 3.1 The window frame: the page card on the shell with the page
  frame, the toolbar (site colours, sidebar toggle, back and forward with
  their history menus, reload or stop, extensions), the status line
  (mode, which-key, messages), the page area (no tabs, crashed page, link
  hints) and the window's own state (full screen, key, screen edges,
  traffic lights on the toolbar's line, the front tab's title). On the
  GPUI build `test_tabs`, `test_interface`, `test_keys`, `test_hints`,
  `test_crash`, `test_private` and `test_session` pass 43 of 44.
- [x] 3.1 The link peek card, with its page, Open in Tab, Close and a
  press outside to dismiss. The regression set passes 45 of 45.
- [x] 3.1 The shell's tint and the space's gradient and texture
  (WorkspaceTint); the inactive cover and the tabs' fade.
- [x] 3.1 Pop-up windows and the private window label. `test_signin` and
  the regression set pass 47 of 47.
- [x] 3.1 A page left from the start page is put in place at once, as the
  page area shows it, so it can draw and lift the start page's cover.
  Before, a window's first page could stay unattached at 0×0.
  `test_external_links`, `test_shell_api` and `test_crash` with the rest
  of the window's modules pass 55 of 55.
- [x] 3.2 The sidebar: tab rows with icons and their tones, groups,
  splits, favourite tiles and folders, New Tab, and the footer.
- [x] 3.2 Hover cards, the tab and group menus, the tab strip with its
  layout, and spaces at work (switching, new tabs joining the space
  showing, `:space` commands, saved spaces). On the GPUI build
  `test_tab_strip`, `test_workspaces` and `test_space_data` pass 18 of 18.
- [x] 3.2 The naming dialog (tabs, groups, folders, spaces), from the tab,
  group and folder menus; moving a tab to another space.
- [x] 3.2 The space switcher, New Space, More, the heading and the strip's
  chip; the switch and space menus, Delete Space with its data; the slide
  with its hint. On the GPUI build the regression set (`test_tab_strip`,
  `test_workspaces`, `test_space_data`, `test_private`, `test_tabs`,
  `test_interface`, `test_session`) passes 36 of 36.
- [x] 3.2 The sidebar's resize edge.
- [x] 3.2 Dragging sidebar rows: reorder, group on contact, pin over the
  favourites, split on the page's drop zones or move to a window of its
  own. The regression set passes 36 of 36.
- [x] 3.2 Dragging favourite tiles: move them, or rest one on another to
  make a folder. The regression set passes 36 of 36.
- [x] 3.2 Dragging strip tabs: reorder, split on the page's drop zones or
  move to a window of their own. The regression set passes 36 of 36.
- [x] 3.2 The folder pop-over; a folder's Rename and Ungroup now find it.
  The regression set with `test_groups` and `test_peek` passes 45 of 45.
- [x] 3.2 The hidden tabs peeking in from the window's edge, beside or on
  top. The regression set with `test_groups` and `test_peek` passes 45 of 45.
  They now come out as part of the window, not as a card over the page
  (`test_hidden_tabs`).
- [x] 3.2 A new tile's pop.
- [x] 3.2 Sidebar bookmarks. The regression set with `test_shell_api`
  passes 55 of 55.
- [x] 3.2 The media player. The regression set passes 45 of 45.
- [x] 3.1 and 3.2 Rows drawn only where they show, so the sidebar and
  strip stay smooth with hundreds of tabs (`merlin_state::visible_rows`):
  with 400 tabs a window's frame takes 3.1 ms at the median, down from
  6.1 ms with every row drawn. `test_long_lists` on the GPUI build.
- [x] 3.1 and 3.2 The plan's checks before an area is ticked. VoiceOver:
  `test_accessibility` finds no control without a name in either tab
  layout, a pop-over, every Settings section, the Library and a private
  window, and the window behind an open sheet is hidden from it, as in
  React (`aria_hidden`, a GPUI edit in UPSTREAM.md). Keyboard-only use:
  `test_keys`, `test_hints`, `test_input`, `test_editor` and
  `test_address` drive the shell by keys alone. Light and dark, Glass and
  Classic: scratch windows captured in each. Reduce Motion: Settings'
  round trip, and every animation reads `theme.reduce_motion`. The
  regression set with the new tests passes 159 of 159.
- [x] 3.3 The address field: the sidebar's pill and the toolbar's field
  with the site and breadcrumb at rest, the whole address, bookmark and
  copy link under the pointer, the security badge, loading bar and Insert
  ring; Chromium's suggestions joined under it as it is typed in, with
  the arrows, Tab's completion, Return and ⌘Return. On the GPUI build
  `test_address`, `test_keys`, `test_hints`, `test_input`, `test_editor`
  and the regression set pass 87 of 87.
- [x] 3.3 Find in page and the command bar (`:` and Command-K), with Run
  a Command. On the GPUI build `test_address`, `test_keys`, `test_hints`,
  `test_input`, `test_editor`, `test_shell_api` and the regression set
  pass 97 of 97.
- [x] 3.3 The address field's waiting-request chip (with prompts, 3.5).
- [x] 3.3 WebKit's engine badge and menu (3.8).
- [x] 3.4 The start page (the falcon in the space colour over the frosted
  search card, its drifting fields, grain and area light, suggestions in
  place, Go, Jump to a tab or file, the window's other pages or the
  private note) and the new-tab pop-up (New tab and ⌘L's Address). The
  site panel is Chromium's, opened by the address field's badge.
  `test_site_panel`, `test_adblock`, `test_adblock_states`,
  `test_defaults`, `test_identity`, 3.3's tests and the regression set
  pass 128 of 128 on the GPUI build.
- [x] 3.4 The back and forward swipe arrow (`page/SwipeArrow.tsx`).
  Built and drawn from the store's `history.swipe`; no test or harness verb
  makes a trackpad swipe, so it is still to be seen by hand.
- [x] 3.5 Prompts and dialogs: site questions in a popover beside the
  address (Escape or a press outside gives their quiet answer), page and
  window questions as dialogs, answers refused for their first moments,
  typed answers sent as they change, the sign-in's password field
  (bullets, no copying, read as a password), the refused sign-in's shake,
  Don't ask again, and refusals under the question. `test_prompts`,
  `test_signin` and the GPUI half of `test_prompt_layout` pass, with the
  regression set (113 of 113).
- [x] 3.5 `test_prompt_layout`'s WebKit case passes on the GPUI build.
- [x] 3.6 Downloads, extensions and the Library: the downloads popover
  with Finder's icons and the flight into its button, the extensions
  popover and an extension's own popup, and the Library's history (by
  day, folded, searched a page at a time), bookmarks (folders, search,
  moves, the editor, New Folder) and every download. `test_downloads`
  and the regression set pass 133 of 133 on the GPUI build.
- [x] 3.6 The bookmarks bar over the page (`BookmarksBar.tsx`).
- [x] 3.6 Dragging a download row out as a file (`FileDragArea`):
  `PopoverRow::with_press` puts GPUI's `on_drag` and its external file
  payload on the row's own press; `test_downloads.DownloadDragTest`
  catches the hand-off to AppKit in background_app.m (`dragged`).
- [x] 3.6 Check the extensions popover and an extension's popup with a
  real extension installed: `test_extensions`, on both builds.
- [x] 3.7 The Settings sheet: its sections, search, Back and Forward, and
  About, Privacy (with Clear Browsing Data), Blocking, Performance,
  Extensions, Spaces and Keys. `test_config` and the regression set pass
  138 of 138 on the GPUI build.
- [x] 3.7 The Config File section, with a multi-line text field.
- [x] 3.7 The General section, with checking for updates (3.10).
- [x] 3.7 The Appearance section and the space colour editor.
- [x] 3.7 The App Icon choices.
- [x] 3.7 Appearance's interface style and glass rows, with glass windows:
  the theme's glass follows Settings (`look.rs`, `glass_for`), each window
  takes its space's colour, and Glass shows the desktop through the
  shell's sidebar vibrancy. `test_appearance`
  on the GPUI build; the regression set with the new tests passes 155 of
  155.
- [x] 3.7 The version in About and in Settings' sidebar (3.10).
- [x] 3.8 WebKit tabs: WebKit's Swift built into a `MerlinNative` static
  library (D8) and shown in the page slot; `state/webkit.ts` ported to
  `merlin-shell/src/webkit.rs` over `merlin_state::webkit_model`
  (routing, leaving Chromium's page, restore, sleep and Memory Saver,
  private sessions, icons, pop-ups, downloads handed to Chromium, page
  commands, the address field, Clear Browsing Data and a space's data),
  with a WebKit page over each side of a split that shows WebKit.
  `test_webkit`, `test_prompt_layout` and `test_auto_pip` (with
  `MERLIN_E2E_PIP=1`) pass 42 of 42 on the GPUI build. The regression
  set passed 139 with 1 skip (`test_open_and_show_a_finished_file`, which
  needs `MERLIN_E2E_DESKTOP=1`) on the build before the split pages.

- [x] 3.9 Onboarding: the film built into `MerlinNative` (D8) and hosted
  as a native view; setup's macOS helpers (default browser, the Dock,
  the CLI, other browsers' data and import) bridged through
  `SetupBridge.swift`; setup's questions, headings and journey motion in
  `merlin-state/src/setup.rs`; the welcome, the wizard, its pages, parts
  and preview in merlin-shell. `test_welcome` 8 of 8 and
  `test_onboarding_behaviors` 4 of 4 on the GPUI build.

- [x] 3.10 Updates: the check against GitHub Releases, the channel,
  automatic checks every eight hours and Update and Restart through
  `ShellUpdate.swift`'s installer (now in merlin-macos's `MerlinNative`,
  reached through `UpdateBridge.swift`); the rules in
  `merlin-state/src/updates.rs` (`UpdateState`, `read_releases`).
  `probe_release_upgrade` reopened the profile both ways between the
  installed 0.5.36 React release and an ad-hoc signed GPUI copy marked
  0.6.0-beta.1.

`test_a_late_activation_after_a_tab_switch_does_nothing` fails on the GPUI
build in some full runs (it passed 4 of 4 alone, and React passes it). It
presses F as soon as browserctl reports the switch back to the hints tab.
At that moment the page has just been attached to the shell again and can
still lay out at 0×0 for about 30 ms, so the hint scan finds no links and
the next key closes the tab in normal mode. Sizing the page after attach
(as the React page view does) made it rarer. What remains is how soon the
shell attaches after the switch; snapshot pacing in hidden test windows is
the likely difference.

**Gate 3** met on 2026-12-10: every area above is ticked in
[PARITY.md](PARITY.md), and all 39 e2e modules pass on one GPUI build
(commit 518e97e's shell): 165 tests in the regression set, 58 in the
eight modules outside it (`test_adblock`, `test_adblock_states`,
`test_auto_pip`, `test_crash`, `test_external_links`,
`test_prompt_layout`, `test_service_worker_reload`, `test_webkit`), and
the 15 opt-in tests that open windows on the desktop, run with
`MERLIN_E2E_PIP=1 MERLIN_E2E_DESKTOP=1`. None failed and none were
skipped. Two checks stay with a person: IME layouts (above) and the
history swipe arrow (PARITY), whose gesture Chromium's HistorySwiper
reads from the trackpad and the harness can't make.

## Phase 4: build, packaging and tools

- [x] `scripts/build_gpui_shell.sh` builds the arm64 release, the
  `MerlinNative` Swift library (through `merlin-macos/build.rs`), the CLI
  and the Dock tile plug-in, with a dSYM for each, and stamps the build.
- [x] Assembly: `scripts/assemble_app.py` (was `assemble_react_app.py`)
  takes the GPUI shell by default; `--shell react` assembles the React
  host until it is deleted. Its tests are `scripts/test_assembly.py`.
- [x] `package_mac.sh` no longer asks for Hermes or `main.jsbundle`, keeps
  the engine and shell API export checks, and names the shell's
  architecture in `build-info.txt`. `match_dsyms.py` finds the Rust
  executable's, the CLI's and the Dock tile's dSYMs next to the shell.
- [x] `sign_app.py`: unchanged; ad-hoc, with library validation off for
  every executable.
- [x] Licences: `shell_notices.py` credits every crate the shell and the
  CLI link (`cargo metadata`, normal dependencies, Apple Silicon), with
  their licence files; GPUI's Apache-2.0 licence and Zed's copyright come
  from the vendored copy, and NOTICE credits GPUI. `licenses.sh` and
  packaging add and check them.
- [x] `scripts/check.sh` runs `cargo fmt --check`, Clippy with warnings
  as errors and `cargo test` in `shell/` too; CI installs the Metal
  toolchain and caches both workspaces.

**Gate 4**, what a script can show: on 2026-12-10 a clean checkout of
6fa5b63 (a fresh worktree and Cargo target) built the shell with
`scripts/build_gpui_shell.sh`, assembled it with `scripts/assemble_app.py`
(no `--shell`) and packaged it with `scripts/package_mac.sh`, its source
stamp clean. The packaged DMG's checksum matches, it holds the app,
Applications, the read-me, licence, NOTICE, third-party notices (320
crates) and build info, and the app is ad-hoc signed with the hardened
runtime and passes `codesign --verify --deep --strict`. What's left is the
person's part of
[install-qualification.md](../install-qualification.md): a quarantined
download on a fresh account, Open Anyway, replacing the previous version,
permissions and macOS 14.

## Phase 5: tests and the performance gate

- [x] The full e2e suite on the packaged GPUI app: the DMG from
  `package_mac.sh` (gpui104, commit e765e9c's shell, ad-hoc signed with
  the hardened runtime), its app copied out and run with
  `MERLIN_E2E_PIP=1 MERLIN_E2E_DESKTOP=1`: 223 tests in all 39 modules,
  none failed or skipped. Again on gpui106 (the caret and text input
  fixes), assembled: 223 tests, all passing, the 15 picture-in-picture and
  desktop tests skipped because the Mac was in use.
- [x] GPUI component tests (`merlin-ui/tests/components.rs`): the gallery
  is drawn in GPUI's test window in light and dark with the accessibility
  tree on, and no clickable goes unspoken; Toggle, Slider, Segmented and
  Button are checked for their role, name and state, and that VoiceOver's
  actions (press, increment, decrement) change them. They found two bugs:
  a tooltip replaced its control's hover listener, so a space button or
  Settings row with a tooltip never knew it was hovered (the tooltip now
  watches the pointer on its own layer); and the gallery drew one text
  field twice, one accessibility node in two places.
- [x] The release checklist (then in `apps/browser/README.md`, now in
  `shell/README.md`) is the GPUI shell's. The maintainer ran it by hand on
  0.6.0 on 2026-12-17 and found nothing wrong.
- [x] Soak (`tests/e2e/probe_soak.py`): each cycle opens five tabs,
  switches through them, navigates one twice and closes the rest, over
  twenty repeating addresses. On gpui104 the browser process went from
  166 to 283 MiB over 1,800 cycles (9,000 tabs), about 5.6 MiB per hundred
  cycles; the React 0.5.36 app grew 18.4 and 9.8 MiB per hundred in two
  runs of 600 cycles (132 to 257 MiB in the first). `vmmap` puts the GPUI app's growth in Chromium's
  PartitionAlloc (VM tag 253), which the Rust shell's allocations share:
  over 600 cycles it grew 50.9 MiB in the GPUI app and 53.0 MiB in the
  React app, the same engine build. So the remaining growth is the
  engine's, not the shell's; React's extra growth is its JavaScript heap.
  The probe's gate (under 8 MiB per hundred cycles in the second half)
  holds for the GPUI app and fails for React's.
- [x] Key press to field (`tests/e2e/probe_keys.py`): `:` at the page to
  the command field taking keys, median 35 ms in the GPUI app against
  128 ms in React's, and a key to showing in the field 3.7 ms against
  5.0 ms. Writing it found a crash in GPUI's text input: AppKit may pass
  no `actualRange`, and GPUI wrote through it (fixed, `docs/UPSTREAM.md`).
- [x] **Gate 5**, section 9's targets: the first back-to-back pair
  (`docs/gpui/baseline.md`, "Gate 5") meets launch, tab switching and 100
  tabs, and the key probe above. It failed two Must rows. Memory at rest
  on the welcome screen was a race in the bench, which read the film's
  renderer just as it was let go, in either shell; the bench now waits
  35 s. Idle CPU after the New Tab entrance was the caret redrawing the
  window twice a second; it now rests after ten seconds. The second pair
  (2026-12-16, after the bench was fixed to keep its copies out of
  Documents) meets launch, idle CPU and 100 tabs, but memory at rest is
  still over React's: 14 MiB on the welcome screen and 46 MiB after the
  New Tab entrance, in the browser process and mostly while the window is
  on screen. The tab switch median is within the run-to-run spread.
  The fifth pair (2026-12-17, shell at `820114e`) has the parked window's
  spent drawables marked volatile, and memory at rest falls to 3.4 MiB
  over React's on the welcome screen (257.4 against 254.0) and 4.4 MiB
  after the New Tab entrance (177.4 against 173.0). Launch (689 against
  763 ms) and 100 tabs (2,333 against 2,384 MiB) are met; idle CPU (0.54
  against 0.52%) and the tab switch median (19 against 18 ms, p95 27 in
  both) are each one step over this time, after being under in the third
  and fourth pairs. Key to field is 29.7 ms (p95 48). So four of six Must
  rows hold strictly and two are within the spread React's own runs show;
  memory at rest is still a few MiB over. What is left at New Tab is the
  frame on screen (14 MiB) where React keeps about 15 MiB of Core
  Animation backing, and about 5 MiB of Metal resources.
  The sixth pair (2026-12-17, shell at `322a6e2`) meets every Must row:
  launch 704 against 791 ms; memory at rest 222.4 against 250.7 MiB on
  the welcome screen and 173.8 against 175.1 MiB after the New Tab
  entrance; idle CPU 0.54 against 0.69%; the tab switch median 19.5
  against 20 ms (p95 42 against 27); 100 tabs 2,330 against 2,385 MiB;
  key to field 28.8 ms. A large bundled picture is now held only in the
  window's atlas once drawn, and a parked window's atlas is volatile too.
  Two rows hold narrowly (New Tab memory by 1.3 MiB, the switch median by
  half a millisecond), so measure them again at every release. The same
  package passed the e2e suite, 223 tests with the 14 picture-in-picture
  and 1 desktop test skipped (they need `MERLIN_E2E_PIP=1` and
  `MERLIN_E2E_DESKTOP=1`).

## Phase 6: beta

- [x] Ship the GPUI build as an ad-hoc signed GitHub prerelease. Published
  on 2026-12-17 as `v0.6.0-beta.1`:
  - `dist/0.6.0-beta.1` packaged, ad hoc and not in development mode,
    from a clean checkout of `cb0e927` (the shell code of `322a6e2`, the
    build that met Gate 5) with the Metal toolchain reinstalled, so its
    shaders were compiled by this build. Its build info records the shell
    and packaging commit `cb0e927` with no uncommitted changes; the DMG's
    SHA-256 is `30b4ff2a…f35488a`. The extracted app passed all 223 e2e
    tests (15 picture-in-picture and desktop ones skipped);
  - the notes, with how to go back, at the top of `docs/RELEASE_NOTES.md`,
    and `docs/RELEASE.md` builds the GPUI shell;
  - the earlier package of `322a6e2` passed 223 e2e tests (the 15
    picture-in-picture and desktop ones skipped while the Mac was in use)
    with one failure:
    `test_a_swipe_over_the_strip_slides_too` timed out waiting for Work
    to slide in, once. Its 160-point swipe is a sixth of the strip, so it
    switched only by speed, which the harness's polled steps lose under
    load; it now swipes two fifths of the strip and passed five runs, two
    of them under CPU load;
  - the packager's freshness check warns that Chromium 159.0.8154.34 lags
    Mac Stable (160.0.8195.45 at the last packaging), which the notes then
    open with; packaging needs `MERLIN_ALLOW_STALE_CHROMIUM=1` until the
    engine is moved to the new Stable;
  - uploaded with the maintainer's approval as the draft prerelease
    `v0.6.0-beta.1`, targeting `cb0e927`, with the DMG and its checksum
    (no dSYMs); the draft's download matched its checksum and the local
    DMG byte for byte;
  - published with the maintainer's approval as a prerelease, not
    Latest (0.5.36 stays Latest, and the Homebrew tap ignores betas); the
    tag `v0.6.0-beta.1` names `cb0e927`, and the public checksum file
    matches the DMG. The install test on another Mac (`docs/RELEASE.md`,
    "Every release") was not recorded before publishing; the maintainer
    ran it on 0.6.0 on 2026-12-17 and found nothing wrong.
- [x] Going back: `tests/e2e/probe_release_upgrade.py` replaced 0.5.36 with
  the packaged beta and the beta with 0.5.36, twice each way: bookmarks,
  history, cookies, the config file, saved workspaces, a credential in the
  test keychain, and a Space with its own data (its record in
  `MerlinShell.spaces`, its cookies) all came through.
- [x] Fix beta reports, once there is a beta. None were filed: the
  published beta had no downloads when Gate 6 was approved, and by the
  time 0.6.0 replaced it the only open issues were the Chromium rebase
  reminders (#8, #9, #10).

**Gate 6** is the maintainer's approval. Met: the maintainer approved it
on 2026-12-17, after the beta was published.

## Phase 7: cutover and clean-up

- [x] `rn-shell-final` tags `main` as it was (`c2ed952`), the last React
  Native code; `gpui-shell` is merged into `main` (`f3b4d29`).
- [x] The React Native app is deleted (`c4b7f85`): `apps/browser`'s source,
  Metro, Babel and TypeScript configuration and its Xcode host and Pods;
  the packages' TypeScript, podspecs, Expo configs and the Swift only React
  Native used; `pnpm-patches/`, `pnpm-workspace.yaml` and every React, React
  Native, Expo and Hermes dependency; `scripts/build_react_shell.sh` and
  assembly's `--shell react`. The Swift D8 kept moved to `shell/native`
  (`MerlinNative`, with the Dock tile and its `AppIcons.swift` in
  `shell/native/docktile`), the app's resources to `shell/resources` and
  the pictures compiled into the shell to `shell/assets` (`e064053`,
  `ea82103`). NOTICE credits Ardia in the Rust ports, which now carry their
  own notices.
- [x] `check.sh` and CI no longer install or run pnpm, and the root
  `package.json` has no `ui:*` scripts. Node only parses the benchmark and
  page scripts; the product build needs none.
- [x] The engine batch (`880662d`): the overlay's `merlin_react_*` files are
  `merlin_shell_*`, `--merlin-react-shell` is `--merlin-shell` (in
  `merlin_shell_bridge_mac.mm` and patch 0094), the patches that include
  them follow, and the ABI headers moved to `shell/include`. Every patch
  applies to 159.0.8154.34 (`verify_patches.sh`). The release engine was
  rebuilt from `main` at `cb81283` on 2026-12-17, incrementally, with the
  overlay linked to a clean worktree; it reads only `--merlin-shell`. Until
  then the shell passed both names; since `9f17cbc` it passes only the new
  one.
- [x] The docs describe the GPUI shell (`a7c6e17`): `README.md`,
  `docs/ARCHITECTURE.md`, `TESTING.md`, `RELEASE.md`, `UPSTREAM.md`,
  `CAPABILITIES.md`, `tests/e2e/README.md`, the new `shell/README.md` (the
  React app's README, with the release checklist) and `DESIGN.md`, now in
  `shell/crates/merlin-ui`. `PRIVACY.md` named nothing React.

**Gate 7:**
- [x] `scripts/check.sh` passes at `a7c6e17` with no pnpm, and the product
  build runs no Node.
- [x] The full e2e suite passes on `main`: first on its shell with the
  engine built before the renames (`a7c6e17`, `--allow-stale`), then on a
  build whose engine and shell both match the checkout (`9f17cbc`, no
  `--allow-stale` or `--allow-other-build`): 223 tests each time, 15
  picture-in-picture and desktop ones skipped. The assembled app has no
  Hermes, JavaScript bundle or React file.
- [x] A stable release ships: Merlin 0.6.1, published as Latest on
  2026-12-17 with the maintainer's approval (`v0.6.1` at `fc0b924`, DMG
  SHA-256 `120da083…eaedf`), signed with "Merlin Release Signing" as 0.5.36
  was. It satisfies 0.5.36's designated requirement with the same leaf
  certificate, which is what 0.5.36's updater checks, and its framework
  loads under the hardened runtime; its main executable is the one the
  e2e suite passed. The public download is byte for byte the package, the
  Homebrew cask follows it, and it replaced 0.5.36 on the maintainer's Mac.
  0.6.0, published an hour earlier from `5e1f640`, was signed ad-hoc by
  mistake, as 0.6.0-beta.1 had been: 0.5.36's **Update and Restart**
  refused it, and an ad-hoc copy can't update itself. Its downloads were
  removed and its page points to 0.6.1; `package_mac.sh` now refuses an
  ad-hoc release package (`fc0b924`). Its Chromium, 159.0.8154.34,
  lags Mac Stable (160.0.8195.45), so the notes open with the security
  notice; the rebase is issues #8 and #9.
