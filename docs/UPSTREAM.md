# Upstream

## Pin

| | |
|---|---|
| Version | **159.0.8154.34** (Mac Stable, checked 2026-11-27) |
| Commit | `4deb883708d3d25100c5aac2148aafc95dae95ac` |
| Machine-readable | `UPSTREAM_PIN` (read by the scripts) |

The scripts expect the Chromium checkout at `~/chromium/src`
(`scripts/bootstrap_chromium.sh` makes one), synced to this tag with the
whole series applied. [TESTING.md](TESTING.md) lists the test suites.

## GPUI (the shell's UI framework)

The GPUI shell (`shell/`, [GPUI_PORT_PLAN](gpui/README.md)) vendors GPUI in
`shell/third_party/gpui`: Ardia's fork, which runs attached to Chromium's run
loop and shows native views (pages, WebKit tabs) under its own content.

| | |
|---|---|
| Source | [ardia-browser/ardia](https://github.com/ardia-browser/ardia) `third_party/gpui` |
| Commit | `95dceb4312173f8b7327d947e831b78b2c8da37a` (main, 2026-12-05) |
| Based on Zed | `a3ce8d5e88e35697b2ba1cf9cb3c6816089b8281` ([zed-industries/zed](https://github.com/zed-industries/zed)); GPUI's own Zed dependencies (`collections`, `gpui_macros`, `refineable`, `scheduler`, `sum_tree` and others) resolve to this revision |
| Licence | Apache-2.0 (`shell/third_party/gpui/LICENSE`), Zed Industries and the Ardia authors |
| Lockfile | `shell/Cargo.lock`, seeded from Ardia's at the same commit |

Copied whole. Later cherry-picks and Merlin's own edits are listed here,
newest first:

| Date | From | Change |
|---|---|---|
| 2027-01-01 | Merlin | A `BackdropPicture` has its own width and shares its pixels (`Arc<[[u16; 3]]>`), where it was 24 by 15 for good: while a Space's colour runs out over the window the picture has a pixel for every 12 points, and goes back to 24 by 15 once it is there. It and `VisualEffectLayers` are cloned now, not copied. Two of `gpui_macos`'s own tests know of the picture at last. See `gpui/src/scene/visual_effect.rs` and `gpui_macos/src/window/backdrop.rs`. |
| 2026-12-26 | Merlin | `on_handler_panic` and `contain_panic`: a panic in an input handler or a main-thread task goes to the app's handler instead of ending the process at the C function AppKit or libdispatch called. An update a panic interrupts puts back the entity, window, global and subscribers it had taken, and the next borrow of the app clears its count of updates. `Window::request_animation_frame` outside a draw, where there is no current view, refreshes the window instead of panicking. See `gpui/src/containment.rs`, `gpui/src/app.rs`, `gpui/src/subscription.rs`, `gpui/src/window.rs` and `gpui_apple/src/dispatcher.rs`. |
| 2026-12-26 | Merlin | `VisualEffectLayers::picture` puts a small picture, 24 by 15 colours stretched smoothly over the window, between a window backdrop's gradient and its overlay gradient, for a Space of several colours: a gradient layer has one direction, and each colour has a side of its own. See `gpui/src/scene/visual_effect.rs` and `gpui_macos/src/window/backdrop.rs`. |
| 2026-12-24 | Merlin | `Window::start_window_move` part way through a press (the address field waits to see whether it is dragged) hands AppKit a press made at the pointer, as `performWindowDragWithEvent:` asks for one. See `gpui_macos/src/window.rs`. |
| 2026-12-18 | Merlin | Stored titlebar drag ownership on the view so AppKit can read it during an occlusion change without taking the window lock twice. See `gpui_macos/src/window.rs`. |
| 2026-12-18 | Merlin | Added an interactive clear style for native glass controls, resetting interaction on reused views. Older systems keep the clear fallback. See `gpui/src/scene.rs`, `gpui/src/window/liquid_glass.rs` and `gpui_macos/src/window/liquid_glass.rs`. |
| 2026-12-17 | Merlin | Parking a window for idleness marks its sprite atlas's textures volatile, and any use of the atlas (inserting a tile, binding a texture, the next frame) makes them ordinary again; if the system emptied any, the atlas starts again empty and `PlatformAtlas::restore_for_frame` makes the frame draw every view again rather than replay cached tiles (`gpui_apple/src/metal_atlas.rs`, `gpui/src/platform.rs`, `gpui/src/window.rs`): about 3 MB of atlas a parked New Tab window held no longer counts against the app. |
| 2026-12-17 | Merlin | `RenderImage::without_pixels` makes a stand-in with the same ID and sizes and a reload closure but no pixels, and `Window::paint_image` decodes such a stand-in again when the window's atlas lacks it (`gpui/src/assets.rs`, `gpui/src/window.rs`): a large bundled picture already drawn into the atlas was held a second time decoded, about 14 MB on the welcome screen. |
| 2026-12-17 | Merlin | `gpui_apple`'s build script reuses an earlier build's compiled shader library when `GPUI_PREBUILT_SHADERS` names its `OUT_DIR` and this build's generated header and shader source are byte-identical to the ones beside it, and fails otherwise: for a Mac whose Metal toolchain is missing (macOS removed it when the disk filled) |
| 2026-12-17 | Merlin | The Metal renderer remembers the IOSurface IDs of the drawables it drew into, and parking a window for idleness marks every one still alive but the one on screen volatile until the window draws again (`gpui_apple/src/drawn_surfaces.rs`): Core Animation cycled through more surfaces than it hands out at once and let go of them only when the window server did, and Gate 5 read the New Tab page 46 MiB over React's. The window's `debug_state` reports how many are volatile, how many were refused and how many IDs were remembered |
| 2026-12-16 | Merlin | Parking a window's drawables (occlusion or idleness) flushes the Core Animation transaction, so the render server lets go of the old-size pool at once: on an idle window it otherwise held two or three full-window drawables for seconds, and Gate 5 read the New Tab page up to 46 MiB over React's |
| 2026-12-16 | Merlin | The macOS window's `debug_state` also says whether its drawables are parked (for occlusion or idleness), whether an idle park is scheduled and how long since its last frame, so a benchmark can tell a window holding its full drawable pool at rest from one drawing |
| 2026-12-11 | Merlin | `attributedSubstringForProposedRange:actualRange:` (macOS): no write through a NULL `actualRange`, which AppKit allows and which crashed the browser when the range asked for ran past the text; the string it returns is autoreleased instead of leaked |
| 2026-12-10 | Merlin | `aria_hidden` (`Element::a11y_hidden`): an element and its subtree left out of the accessibility tree, as the window behind a modal sheet is |
| 2026-12-09 | Merlin | `frame_tap::set_draw_hidden_windows`: a test instance's windows keep drawing while hidden or occluded, as the frame tap's do, so the e2e suite can see them draw behind other apps' windows |

To update: copy `third_party/gpui` from a newer Ardia commit, record it
above, build `shell/` and run its tests and the e2e suite.

## Patch inventory

`patches/` holds **131 patches**, the only edits to upstream files. Merlin's own
code lives in `overlay/` and is symlinked into the checkout. Numbers are never
reused: gaps are patches that were removed (0002, 0003, 0005, 0006, 0010,
0011, 0013, 0047 and 0057 with the Views interface on 2026-11-11; 0064 with
Widevine on 2026-11-13; 0061 with the rebase onto 159 on 2026-11-27).

`scripts/apply_patches.py --src <checkout> --check` validates the series
without modifying the checkout. The overlay installer uses the same helper to
handle already-applied and overlapping patches while preserving unrelated
checkout changes; it fails on conflicts rather than resetting files.

### Window, ownership and the shell

| Patch | Purpose |
|---|---|
| 0001 `embedder-window-features-own-modal-browser` | `EmbedderBrowserWindowFeatures` owns one `ModalBrowserController` per normal window, Chromium's hook for embedders |
| 0012 `merlin-cmd-s-hides-tabs` | Save Page As moves to Shift-Command-S, so Command-S reaches the window, which hides the tabs |
| 0067 `merlin-shell-api` | Exports `MerlinEngineGetAPI` from the framework (the C ABI in `shell/include`) and registers the `merlin.shell.appearance` pref |
| 0068 `merlin-react-window` | Normal and pop-up windows are a shell window without `BrowserView` (`CreateReactBrowserWindow`, `merlin_shell_window_mac.mm`); the controller is created in `InitPostWindowConstruction` |
| 0069 `merlin-react-permissions` | Permission prompts in shell windows go to the shell's prompt instead of a Views bubble |
| 0070 `merlin-react-script-dialogs` | `alert`/`confirm`/`prompt` and before-unload dialogs go to the shell |
| 0071 `merlin-react-passwords` | Save and update password offers go to the shell (the window has no toolbar to anchor a bubble) |
| 0072 `merlin-react-no-side-panel` | Reading mode and toasts take their no-side-panel paths instead of failing a check when a window closes |
| 0073 `merlin-shell-pages` | `ShowSettings`, `ShowHistory`, `ShowDownloads` and `ShowBookmarkManager` open the shell's panels; typed `chrome://` URLs still open Chromium's pages |
| 0074 `merlin-react-prewarm` | With `MERLIN_PREWARM=1`, the shell starts loading in `PostCreateThreads`; off by default (measured slower) |
| 0075 `merlin-react-window-no-first-frame-wait` | The window shows when the shell has drawn, without waiting for an empty compositor frame |
| 0076 `merlin-spare-page-compositor` | Keeps one page compositor ready, so a tab switch doesn't create one |
| 0077 `merlin-auto-pip-pref` | Registers the "float videos when you switch tabs" pref (`merlin_auto_pip.h`) |
| 0078 `merlin-rounded-pip-window` | Rounds the frameless picture-in-picture window and its shadow |
| 0093 `merlin-auto-pip-page-visibility` | Automatic picture in picture follows the shell's page visibility (`merlin_auto_pip.cc`) instead of Chromium's tab and occlusion signals, and reports whether a page was asked to float |
| 0097 `merlin-instant-pip-window` | The floating video window appears at once on macOS, without Chromium's half-second fade-in |
| 0098 `merlin-site-boundary` | Exposes Chromium’s public suffix comparison for WebKit popup routing |
| 0158 `merlin-find-that-points` | Find in page says where a match will be once the page is at rest, for the shell's ring, and the page glides to a match out of sight, unless Reduce Motion is on |
| 0094 `merlin-no-reading-mode-voices` | The shell doesn't register the component with reading mode's voices (`WasmTtsEngine`, about 23 MB): it has no reading mode (0072) |

### Name, icons and visible strings

| Patch | Purpose |
|---|---|
| 0004 `merlin-name-and-icon` | Product name, icon and profile folder follow the `BRANDING` file |
| 0007 `merlin-strings` | "Chromium" and Google product phrases become Merlin in visible strings. Generated by `scripts/rebrand_strings.py --patch`; regenerate rather than rebase it |
| 0008 `version-logo-follows-branding` | `chrome://version` takes its logo from `${branding_path_component}` |
| 0009 `merlin-product-icons` | Chromium's inline WebUI and vector product icons draw the Merlin glyph. Generated by `scripts/rebrand_icons.py --patch` |
| 0033 `merlin-visible-product-names` | Remaining desktop product names, with exact external and compatibility exceptions |
| 0034 `merlin-presentation-artwork` | Password, profile, settings and bookmark promotional artwork |
| 0036 `merlin-private-identity` | Private-window product and mode artwork |
| 0039 `merlin-devtools-presentation` | DevTools tokens and localizable labels |
| 0042 `merlin-diagnostic-decoration` | DevTools product and frame art, diagnostic labels |
| 0043 `merlin-devtools-controls` | DevTools navigation, checkbox and focus roles, button geometry |
| 0056 `merlin-menu-bar-icon` | The menu bar item shows Merlin's tulip |

DevTools is Chromium's pinned nested Git dependency
(`3d48567555b6795967c376050698efe2bf4f0f98`). Verify those patches against the
revision in the pinned tree's DEPS, never an unrelated DevTools HEAD.

### Chromium's own surfaces (Views and WebUI)

These restyle surfaces the shell does not replace: Chromium's internal
`chrome://` pages, app and DevTools windows, menus and bubbles Chromium still
draws, the fullscreen exit bubble and picture in picture. They also apply in
upstream browser tests, which run without the shell.

| Patch | Purpose |
|---|---|
| 0032 `merlin-shared-presentation` | Shared WebUI tokens and controls, native dialog geometry, password presentation |
| 0035 `merlin-media-print-private-details` | Media controls, print surroundings, private-page styles, search box marks |
| 0037 `merlin-password-status-headers` | Password authentication and status headers |
| 0038 `merlin-theme-before-profile-ui` | Theme registered before first-run and profile UI |
| 0040 `merlin-component-fallbacks` | WebUI component fallback roles and prominent-action colours |
| 0041 `merlin-autofill-passkey-headers` | Autofill, payment and passkey/PIN decorative headers |
| 0044 `merlin-media-layout` | Merlin's media cards, header and transport rows |
| 0045 `merlin-media-permission-wrap` | Responsive cast-permission notice in compact media cards |
| 0049 `merlin-popup-controls` | Merlin's shapes for the buttons, toggles and checkboxes in bubbles and dialogs (`ui/views/merlin_style`) |
| 0050 `merlin-native-popups` | Permission, page info and profile menu layouts |
| 0055 `merlin-picture-in-picture` | Merlin's picture-in-picture controls |
| 0058 `merlin-menus` | Rounded panels and roomier rows for menus Chromium draws |
| 0059 `merlin-glass-popovers` | Frosted glass behind bubbles and menus on macOS |
| 0062 `merlin-popup-placement` | Bubbles hang from Merlin's address field (`BrowserView` windows only) |
| 0063 `merlin-popover-width` | One 260 DIP bubble width |
| 0066 `merlin-appearance-geometry` | Runtime corner and density metrics for bubbles, menus and controls |
| 0159 `merlin-floating-video-moves` | The floating video's play and pause, its track arrows and its line move as the player in the sidebar does (`overlay/components/modal_browser/spring_animation.h`) |

**Audit before the next rebase.** 0062 targets controls only a
`BrowserView` window has, and normal windows no longer have one (0061, the
find bar restyle, was dropped for the same reason when upstream rewrote that
bar in 159). Several
others may only matter for app and DevTools windows. Each kept patch is a
conflict to resolve on every Chromium update, so drop the ones no surface
needs.

### Behaviour and defaults

| Patch | Purpose |
|---|---|
| 0048 `merlin-no-hidden-tab-search-preload` | No Tab Search page preloaded in a hidden renderer (`--enable-features=PreloadTopChromeWebUI` restores it) |
| 0051 `merlin-single-profile` | One profile: no profile picker at startup, no guest mode or adding profiles (even by policy), no Profiles menu |
| 0052 `merlin-no-search-prewarm` | No hidden Google warm-up prerender on address-bar changes |
| 0053 `merlin-quit-without-hold` | Command-Q quits at once |
| 0054 `merlin-tab-thumbnails` | Every tab keeps a thumbnail for the Control-Tab switcher |
| 0060 `merlin-no-chromium-promos` | No in-product help, tutorials or promo bubbles |
| 0065 `merlin-features-off-by-default` | Gemini, Lens, Help me write, Cast and the built-in AI APIs are off unless enabled by name |

`--modal-browser-upstream-defaults` turns 0048, 0052, 0060 and the controller's
defaults back to Chromium's, for upstream tests.

### Native ad blocker

Patches **0014–0031 and 0046** register the browser, renderer and Rust
targets; install request, document, worker, Service Worker controller,
WebSocket, WebTransport and window hooks; preserve deferred response bodies
and additive CSP; partition Blink decoded-resource caches by policy context;
prune empty namespaces; and compose Early Hints factories with embedder
policies. 0015 and 0021 register deterministic tests. These hooks preserve
CORS/ORB, site isolation, sandbox, permission and extension checks. Rerun the
blocker's browser, renderer and loader tests whenever the pin changes.

## Is a rebase due?

```bash
scripts/check_upstream.py
```

compares `UPSTREAM_PIN` with the newest Mac Stable on chromiumdash (exit 1
when behind). Exit 0 requires both the version and Chromium commit to match
the Mac Stable response. Exit 2 means the check is unconfirmed: the pin is
ahead, the commits differ, the response is invalid, or the request failed.
An ahead pin is not treated as Stable or as a request to downgrade. `--json`
includes `status`, both commits and `rebase_due`; an unsuccessful fetch or
validation reports `status: "error"` and `rebase_due: null`. Automation
should check the exit status as well. Run it before every release.

`scripts/verify_patches.sh` downloads exactly the patched upstream files at
the pinned tag and applies every patch in order with `git apply --check` and
`git apply`. That proves the series applies; compiling and running are
separate checks.

## Rebase procedure

This updates the Chromium checkout to a new tag and reapplies the series;
it is not a `git rebase` of this repository. Run each step in order and
stop at the first failure. Sync and a full build can take hours, so keep
the Mac plugged in, and never run two builds against one output directory.

1. Pick the new Mac Stable tag from chromiumdash and verify the series before
   changing the pin: `TAG=<new> scripts/verify_patches.sh`. A failure means a
   patch needs refreshing against that tag; keep it minimal. Patch 0007 is
   generated: regenerate it with `scripts/rebrand_strings.py --patch` rather
   than rebasing it.
2. In `~/chromium/src`, check `git status`: expect the tracked changes
   Merlin's patches made and the overlay's untracked symlinks. Keep the
   tracked changes in a named stash (never `git reset --hard` or
   `git clean`), then move to the tag and sync:

   ```bash
   git stash push -m "before Merlin Chromium update to <new>"
   git fetch --depth=1 origin refs/tags/<new>:refs/tags/<new>
   git checkout --detach refs/tags/<new>
   caffeinate gclient sync -D
   ```

   Do not pop the stash onto the new source: it holds the old applied
   patches. Keep it for recovery.
3. Write the tag, the checkout's `git rev-parse HEAD` and today's date to
   `UPSTREAM_PIN`. From this repository run `scripts/apply_overlay.sh`
   (which applies the series) and `scripts/check.sh`. In the checkout:

   ```bash
   gn gen out/Modal
   gn check out/Modal '//chrome/browser/ui/modal_browser/*'
   caffeinate autoninja -C out/Modal -j 4 chrome browser_tests
   ```

   Save the first real compiler error; API changes need overlay changes,
   which rebuilding alone won't fix. If Rust or FFI compilation fails,
   compare the vendored `cxx` version with the Cargo pin.
4. Re-read the APIs in [ARCHITECTURE.md](ARCHITECTURE.md) ("Chromium entry points used") and
   the `BrowserWindow` overrides in `merlin_shell_window_mac.mm`: upstream
   adds and removes `BrowserWindow` methods often, and `OpenGURL` is marked
   for removal.
5. Run `scripts/check.sh`, then the ad-blocker suite
   (`scripts/run_browser_tests.sh`) and the upstream suites
   (`scripts/run_browser_tests.sh 'BrowserViewTest.*:BrowserCommandsTest.*:BrowserCommandControllerBrowserTest.*'`,
   then `scripts/run_browser_tests.sh 'FindInPageControllerTest.*'`). The
   runner adds `--modal-browser-upstream-defaults` for upstream suites.
6. Build the release engine (`scripts/build_release.sh`), rebuild the shell
   (`scripts/build_gpui_shell.sh`), assemble them
   ([shell/README.md](../shell/README.md)) and run `scripts/run_e2e_tests.sh`
   against the assembled app. Then work through the release checklist in
   [shell/README.md](../shell/README.md) for what the end-to-end tests can't see.
7. Record the build and results, then commit the pin, patch and API
   refreshes and the documentation as "Rebase onto <version>".

Follow Stable, not `main`: Stable is what receives security fixes.

## Security responsibility

* Track Chrome Stable releases and their security notes. Target: a rebased,
  tested release within 3 days of a Stable security release, within 24 hours
  when Google marks a fix as exploited in the wild. `scripts/check_upstream.py`
  detects them; people get the release through Homebrew or the download.
* Keep security-sensitive changes minimal. The native blocker needs explicit
  `//content` and `//third_party/blink` hooks for worker responses, document
  lifecycle and memory-cache policy (0014–0031, 0046). Do not weaken sandbox,
  network security or permission checks; keep each hook covered by native
  tests and repeat them after every Chromium update.
* Never ship with sandbox, site isolation, interstitials or permission checks
  weakened. Safe Browsing lookups need a Google API key that forks don't
  have, so they do not run (see the release notes' limitations).
* Own branding and bundle ID; no Google Chrome trademarks or assets. Both
  build configs set `branding_file_path` to Merlin's `BRANDING`, with
  proprietary codecs and without Widevine (DRM sites open in WebKit).
* Release policy: GitHub Releases without Developer ID signing or Apple
  notarization; neither is a release blocker ([RELEASE.md](RELEASE.md)).
