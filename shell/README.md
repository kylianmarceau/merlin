# Merlin's shell

Merlin's interface: every normal browser window and the pop-ups pages open,
drawn by a Rust executable with [GPUI](https://gpui.rs/). It replaced the
React Native macOS shell in 0.6 (the last of that code is at the
`rn-shell-final` tag). It is not a WebUI skin or a second browser engine:
Chromium still owns every page, profile and browser service. How it was
ported, and every ported behaviour with its React and Rust sources, is in
[docs/gpui](../docs/gpui/README.md). The release checklist at the end lists
what each release is checked for by hand.

## First launch

Chromium marks a new regular profile as pending until setup completes.
The GPUI window hosts the offline page in `resources/Onboarding` in a
dedicated, non-persistent WebKit view. Its message handler is scoped to the
bundled file. The preview animates captures of the native browser. The
settings and import operations live in `crates/merlin-shell/src/onboarding*.rs`
and `native/Onboarding*.swift`. No browser tab has access to this bridge.

Run `scripts/run_e2e_tests.sh test_onboarding` on an assembled build for
fresh-profile, restart and upgrade coverage.

## Ownership

| Layer | Location | Owns |
| --- | --- | --- |
| Chromium | `overlay/chrome/browser/ui/modal_browser/` (`merlin_shell_*`) | Browser windows, WebContents, navigation, profile data, permissions, find sessions and dialog decisions |
| C ABI | `shell/include/` | Versioned engine calls and events and host root creation (ABI 1); no C++ objects cross the framework boundary |
| Executable | `crates/merlin-shell` | `main` (loads Chromium, calls `ChromeMain`), `MerlinShellGetAPI`, one GPUI root per engine-owned window, and the features |
| Bindings | `crates/merlin-abi`, `crates/merlin-protocol` | The two headers in Rust with `catch_unwind` at every entry; snapshot, event, call and request types and the generated vocabulary |
| State | `crates/merlin-state` | A store per window, its actions, validated snapshots and the rules for which overlays show; no GPUI |
| Look | `crates/merlin-theme`, `crates/merlin-ui` | Tokens, motion and palette; the component library ([DESIGN.md](crates/merlin-ui/DESIGN.md)) |
| AppKit | `crates/merlin-macos` | Native views, menus, SF Symbols, glass, user defaults (`MerlinShell.*`) |
| Swift | `native/` | WebKit pages and picture in picture, the update installer and the Dock tile plug-in, built into `libMerlinNative.a` |
| Resources | `assets/`, `resources/` | Pictures compiled into the shell; the app icons and the privacy manifest the app bundle carries |

Chromium remains responsible for process startup and the event loop. The
shell must not call `NSApplicationMain` or install a competing delegate.
Browser windows and the pop-ups pages open use a custom macOS window with one
GPUI root, without constructing `BrowserView`. Each active page's existing
NSView is embedded in the shell's layout. App and DevTools windows keep the
upstream implementation.

Calls run on Chromium's UI thread. The bridge checks window and tab
ownership and validates prompt actions. Snapshots have session and revision
IDs; subscriptions are established before the initial read, and stale
snapshots are discarded. Native changes are coalesced outside tab-strip
mutation callbacks and sent at most once a frame. The shell never keeps a
second authoritative tab list or writes Chromium profile files.

Speed-sensitive paths stay native:

- **Startup.** The shell starts with the first window. Chromium can start it
  earlier, in `PostCreateThreads` (`patches/0074`), with `MERLIN_PREWARM=1`.
  `MERLIN_STARTUP_TRACE=<file>` logs the shell's startup phases.
- **Tab switches.** When Chromium activates a tab, the engine moves the new
  page's view into the place the shell gave the previous one
  (`RevealActivePage`); the shell redraws the sidebar after.
  `MERLIN_TRACE_FILE=<file>` logs each page shown, for benchmarks.
- **Snapshots.** Snapshots carry running and recent downloads only; the
  Library asks for the rest with `downloads.list`.

Site questions (permissions, passwords, autofill, translation, site
information) are anchored popovers beside the address that leave the page
usable; page and window questions are dialogs. Both take priority over the
command menu and the shell's own popovers. Browser errors appear in the
status line. Quiet requests wait behind a toolbar chip. Dialog callbacks,
permitted actions and input drafts stay tied to native request IDs.

## The bridge's vocabulary

The ABI headers in `include/` are canonical; run
`python3 scripts/sync_shell_headers.py` after editing them, to update the
overlay's copies. The bridge's vocabulary is defined once, in
`include/merlin_shell_vocabulary.json`: every method name (`calls`,
answered at once; `requests`, answered by a `reply` event; and the
`nativeOnly` ones the shell doesn't call) and the values arguments such as a
download action, split side or preference key may take. The same script
generates `crates/merlin-protocol/src/vocabulary.rs` and the overlay's
`merlin_shell_vocabulary.h`. Its `--check`, in `scripts/check.sh`, fails
when either generated file differs from the table, or when native shell
code spells a method name as a string literal (compare against
`shell::method::k…`) or uses a `shell::…::k…` constant the table doesn't
define. Prompt action IDs aren't in the table: native code defines them per
prompt, sends them in the snapshot and accepts only those.

## Building

```sh
scripts/build_gpui_shell.sh        # shell/target/release/MerlinShell.app
python3 scripts/assemble_app.py \
  --engine-app ~/chromium/src/out/Release/Merlin.app \
  --shell-app shell/target/release/MerlinShell.app \
  --output shell/target/assembled/Merlin.app
(cd shell && cargo test --workspace)
```

`scripts/build_release.sh` and `scripts/build_gpui_shell.sh` stamp each
product's Info.plist with the commit and uncommitted changes it was built
from and its binary's UUID (`scripts/stamp_build.py`). Assembly refuses a
product whose sources (the overlay, patches and root Rust crates for the
engine; `shell/` for the shell) differ from the checkout's, or whose binary
changed after it was stamped. `--allow-stale` assembles it anyway, says so
in the manifest, and the e2e runner and packaging then refuse it. Assembly
keeps Chromium's framework, helpers, identity, icons, URL handlers and
permission descriptions, adds the shell's resources, Dock tile plug-in and
helpers, and replaces only the browser executable.
`Contents/Resources/merlin-shell-build.json` records the source commit and
any uncommitted product changes, each product's stamp, the lockfiles'
hashes and every binary's UUID. [docs/RELEASE.md](../docs/RELEASE.md)
packages it.

### Deliberate limits

- Side-panel extensions report that side panels are not part of Merlin, and
  `chrome.action.openPopup()` from an extension is not supported.
- There is no Reading mode: Chromium's needs its side panel. The command
  registry offers only commands that work, so `:read` isn't one.
- Card upload to a payments account, IBAN, virtual cards and Autofill AI offers
  are not shown; their controllers see no bubble and continue.
- The fullscreen exit/security indicator remains Chromium's native bubble.
- App and DevTools windows still use the upstream window implementation.
- Saved passwords, site permissions, cookies, certificates and similar
  specialist pages open Chromium's own pages from Settings.
- Send-tab-to-self (needs Google Sync) and enterprise download scanning still
  expect Chromium's toolbar; Merlin does not enable either.

### Spaces' data, no profile UI

Merlin has no profile UI: the shell has no profiles popover or `profiles.*`
requests, and Chromium's avatar bubble does nothing in a shell window. A
space can keep its own data instead (`Space.data`, `Snapshot.data`): the
snapshot says which data the window holds, the window places tabs only in
its own data's spaces, and `spaces.showData`, `spaces.newData`,
`spaces.moveTabToData` and `spaces.deleteData` ask Chromium to show, make,
move a tab to or delete another data's window. The interface calls it a
space's data, never a profile.

### Release checklist

`tests/e2e` drives the assembled app for keys, hints, tabs, splits, config,
the Merlin CLI, workspaces, the editor, ad blocking, groups, Peek, spaces and
their swipes, native menus, prompts and picture in picture, and
`crates/merlin-ui/tests/components.rs` reads the components'
accessibility tree. Run the whole suite on the packaged app, with
`MERLIN_E2E_PIP=1 MERLIN_E2E_DESKTOP=1`, and `scripts/check.sh`. Then check
by hand, on the packaged app, what neither can see:

- Window lifecycle and multi-window routing: new, close, reopen, a second
  window's keys reaching it; quitting with several windows; the crash page.
- Focus between the page and the shell: a click on the page takes the
  keys, Escape and ⌘L give them back; split views (both halves visible,
  focus on click).
- Text input in the address field, the command bar and Settings' fields
  on a Japanese, a Chinese and a dead-key layout (marked text, candidates,
  ⌥E E).
- Light and dark, Classic and Glass, every accent; Reduce Motion and
  Reduce Transparency in macOS; the page frame at 0 and at its widest.
- VoiceOver: the sidebar, the toolbar, a dialog (nothing behind it is
  read), Settings' controls (sliders step, switches flip), the command bar.
- Both tab layouts, the sidebar hidden and peeking, full screen (the
  toolbar and traffic lights, exiting), private windows.
- The history swipe arrow with two fingers on a trackpad, and space swipes.
- Native layering: popovers, menus and tooltips above the page; outside
  clicks on the page closing them; dragging and double-clicking the toolbar
  and the strip; right-click tab menus; extension popups sized to their
  content; pop-up windows.
- Permission queues and the quiet request chip, JavaScript and
  before-unload dialogs, downloads, password and address save offers,
  translation, extension actions.
- Settings and config saving, history paging, bookmark folders and moves.
- Updates: Check Now and Update and Restart from a beta to the next.

Source and syntax checks cannot establish that these work at runtime. Compare
benchmarks only after a fresh build, using the same engine build type and test
conditions as the previous baseline ([docs/gpui/baseline.md](../docs/gpui/baseline.md)).
