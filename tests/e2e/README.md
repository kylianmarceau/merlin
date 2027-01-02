# End-to-end tests

These tests drive a real, assembled `Merlin.app`: Chromium, the GPUI shell
and Merlin's modal layer together, as people run it. They replace the
in-Chromium `ModalBrowserBrowserTest` and `MerlinIdentityBrowserTest` suites
that were deleted with the Views interface in `5729e15`, and they need no
Chromium checkout or `browser_tests` build.

```bash
scripts/run_e2e_tests.sh                    # complete default suite
scripts/run_e2e_tests.sh test_hints         # one module
scripts/run_e2e_tests.sh test_shortcuts     # GPUI window shortcuts and Control-Tab
MERLIN_APP=/path/to/Merlin.app scripts/run_e2e_tests.sh
MERLIN_E2E_PIP=1 scripts/run_e2e_tests.sh test_auto_pip   # shows a floating window
MERLIN_E2E_MODELS=<folder> scripts/run_e2e_tests.sh test_translation  # a real translation; see the test's top
MERLIN_E2E_DESKTOP=1 scripts/run_e2e_tests.sh test_downloads  # opens a file and Finder
scripts/run_e2e_tests.sh --allow-other-build                # test a build of other sources
```

The app defaults to `shell/target/assembled/Merlin.app`, then
`/Applications/Merlin.app`. Requirements: the system `python3` (3.9 or later,
no packages) and Xcode's command line tools.

## Which build was tested

Every run starts by naming the app it tests: its path, the Mach-O UUIDs of the
host executable and `Merlin Framework`, the commit it was assembled from and
the checkout's commit. Quote that header when reporting a result.

`scripts/assemble_app.py` records `sourceCommit` and `sourceChanges` (a
digest of uncommitted changes to the product sources: `overlay`, `patches`,
`shell`, `tools`, the root crates and the build inputs that
`scripts/lib/source_state.py` lists) in the app's
`Contents/Resources/merlin-shell-build.json`. The runner refuses an app whose
product sources differ from the checkout's (an app from a commit that changed
only tests, docs or scripts still matches), and one assembled before the
record existed, such as an installed release, so a pass always describes the
code in front of you. Changing or committing tests, docs or scripts needs no
new build. To test another
build on purpose, such as an installed release, pass `--allow-other-build` (or
set `MERLIN_E2E_ALLOW_OTHER_BUILD=1` when running `unittest` directly); the
header then says why it differs. `python3 tests/e2e/merlin_e2e.py
--check-build` prints the header and checks without running anything.

The record says which sources the products were assembled with. That the
products themselves were built from those sources is the assembler's check
of each product's build stamp. An app assembled with `--allow-stale` says so
in its record, and the runner refuses it like an app from another commit.

## How it works

Each test class starts one Merlin and each test starts from one tab on a
fixture page (`MerlinTestCase.reset`).

- **Isolation.** A throwaway `--user-data-dir`, `XDG_CONFIG_HOME` (so
  `config.toml`), `XDG_DATA_HOME` (so workspaces), download folder (seeded
  into the profile's preferences, so nothing lands in `~/Downloads`),
  browserctl socket and DevTools port; `--use-mock-keychain`. WebKit pages
  get a folder of the run's own (`MERLIN_WEBKIT_TEST_FOLDER`): a data store
  made for the run (`WKWebsiteDataStore(forIdentifier:)`, removed when the
  instance closes) and an icon cache, so tests never read or clear your
  WebKit sign-ins. The runner tests a copy of the app (an APFS clone) under
  its own bundle ID, `io.github.kylianmarceau.merlin.e2e`, so the
  interface's settings and spaces go in that copy's preferences domain,
  which each instance starts with empty; the harness refuses to launch an
  app under any other bundle ID. Your own Merlin keeps running and its
  profile, config, sign-ins and clipboard are not touched. No test reads or
  writes the clipboard. Shell preferences live in the app's macOS defaults,
  which tests only read. A process-only defaults argument disables the new-tab
  pop-up, so tab tests do not depend on your saved choice; the shell's unit
  tests cover the pop-up.
- **Never in front.** The app is launched with `open -g -j -n` and
  `background_app.m`, injected with `DYLD_INSERT_LIBRARIES`, makes the
  browser process a background app whose activation is prohibited, as the
  old browser-test shim did. Its window never takes the keyboard from you.
  This needs a build without the hardened runtime, which Merlin's ad-hoc
  signed releases are.
- **A locked Mac will do.** GPUI draws by the display's ticks, and a display
  that sleeps, as it soon does behind a locked screen, has none: nothing a
  test waits for would ever appear. `background_app.m` notices that and asks
  the shell's windows for their frames itself. Sound and anything that needs
  the window server to composite still want the screen awake.
- **Real keys.** Keys go through DevTools' `Input.dispatchKeyEvent` with a
  native key code, so Chromium builds an NSEvent and the key takes the real
  path: `Browser::PreHandleKeyboardEvent` → `ReactBrowserWindow` →
  `ModalBrowserController`. A key without a native code would be marked
  `skip_if_unhandled` and never reach Merlin.
- **Window shortcuts.** `test_shortcuts` gives the hidden GPUI window
  AppKit key equivalents, key-down and key-up events and Control changes
  through `background_app.m`. Sending keys directly to Chromium would skip
  the focus change from New Tab to the page. The shim can send several
  strokes in one turn of the event loop or pause with Tab or Control held.
  `hold q 250` keeps Command-Q down for that long and lets Q go through the
  application, which is how Chromium passes on a key-up AppKit would keep.
  The tests check the highlighted card through accessibility and the
  active tab through browserctl. One test pauses a real search request
  using DevTools, sends Command-S while the result is loading, then
  supplies the fixture page and verifies that it receives the next
  unbound key without a click.
- **Observations** come from the page (DevTools `Runtime.evaluate`: scroll
  position, focus, a log of the keys the page received, visibility), from
  browserctl (tabs, pins, windows) and from the local server (which requests
  arrived). Every `*.test` host resolves to the local server.
- **The shell's own API.** browserctl's other requests take the modal
  command path. The shell's buttons and panels call the bridge instead
  (`EngineClient` → `merlin_shell_bridge_mac.mm` → services).
  `browser.shell_call(method, args)` sends `{"cmd": "shell-call", "method",
  "args"}`, which runs that method for the front window through the same
  dispatcher and returns its result; a request (`settings.*`, `bookmarks.*`,
  `downloads.list`...) answers once its reply event arrives, or fails after
  30 seconds. Method names are those in
  `shell/include/merlin_shell_vocabulary.json`. Merlin accepts it
  only when started with `--merlin-test-shell-api` and a `--user-data-dir`,
  which the harness passes (a class sets `shell_api = False` to leave it
  out); a person's browser refuses it. Such an instance also leaves the
  system clipboard alone: yanks and copies say what they would copy.
- **Late answers.** Merlin asks pages things asynchronously (where a hint's
  target is, the scroll position for a mark) and must drop an answer that
  arrives after the page it describes stopped being the one shown.
  `browser.keep_page_busy(seconds)` blocks the active page's renderer, so
  Merlin's script there answers only afterwards, and `later(seconds, action)`
  does something else meanwhile (switch tabs through browserctl) on another
  thread, while the key press waits on the busy page.

## Browser speed and memory

Set `MERLIN_APP` to an assembled app and run one command at a time on an
idle Mac. To compare an older build, pass `--allow-other-build` and use the
same checkout of the probes. Alternate the order of the apps and compare
several runs. The runner prints build revisions and binary UUIDs.

```bash
export MERLIN_APP="$PWD/shell/target/assembled/Merlin.app"
export CHROMIUM_SRC="$HOME/chromium/src"
scripts/run_e2e_tests.sh probe_runtime probe_workloads probe_previews
scripts/run_e2e_tests.sh probe_external
scripts/run_e2e_tests.sh probe_resources probe_gallery probe_frames probe_strip
scripts/run_e2e_tests.sh probe_navigation probe_overlays probe_history
scripts/run_e2e_tests.sh probe_list_refresh
scripts/run_e2e_tests.sh probe_sources probe_sites probe_fonts
scripts/run_e2e_tests.sh probe_control_t
scripts/run_e2e_tests.sh probe_strip_scroll
scripts/run_e2e_tests.sh probe_tab_switching
scripts/run_e2e_tests.sh probe_page_scroll
scripts/run_e2e_tests.sh probe_canvas_pools
scripts/run_e2e_tests.sh probe_canvas_workers
scripts/run_e2e_tests.sh probe_webgl
scripts/run_e2e_tests.sh probe_closed_tabs
scripts/run_e2e_tests.sh probe_browserbench
scripts/run_e2e_tests.sh probe_desktop_memory
```

The runtime probes cover launch, opening windows and tabs, navigation,
address drafts, session restore and switching. The workload probes add
dynamic tables, multiple sites, hidden windows, stylesheets, scripts,
image galleries and child frames. They sum the physical footprint of
the app's processes on macOS. Timings reported as pairs are the median
and 95th percentile in milliseconds. Tab presentation comes from
Chromium feedback. The page visibility measurement waits for two
animation frames in the document.

`probe_tab_switching` measures 80 switches among six of eight loaded
pages at four different pauses between switches. It records successful
presentations, failures, saved frames, CPU time and process footprint.
Only successfully presented frames contribute to latency. Afterward it
compares each page's screenshot to the original and checks for reloads.

`probe_strip.Bulk.test_burst` adds 320 Start tabs and closes them in
reverse order beside one live document. It checks the original document
survived and counts tab rows and encoded bytes in Chromium's delivery
trace. The command timings end at the reply. Use `probe_tab_switching`
for the delay until a page reaches the screen.

`probe_strip_scroll` sends 152 scroll events through AppKit in each of
the 480-tab layouts. It checks which tabs respond to a pointer at both
ends of the strip or sidebar and verifies selection and order after the
scrolls. Compare process CPU time per sweep. Input delivery is paced by
the harness and does not measure the display's maximum frame rate.
The `Icons` case uses a sidebar of 96 pages with different 32-pixel PNGs.
It measures the first pass and four later sweeps separately and checks
that scrolling never fetches an icon again.

`probe_page_scroll` fills four local article windows, scrolls them, and
measures process memory after 22 and 72 seconds of rest. It records scroll
intervals from page callbacks and compares the full screenshot of each
window after scrolling back. Use a compositor trace to check dropped frames
or missing tiles between those screenshots.

`probe_canvas_pools` animates four 1280 × 720 canvases in the foreground
and pauses for 11 seconds, three times each for 2D and WebGPU. It checks
a pixel from each canvas and compares screenshots across each pause.
The resume interval ends at the second animation callback, after the
first new draw. A missing WebGPU adapter skips just the WebGPU case.

`probe_canvas_workers` holds transferred images in workers while the page
is idle. It checks pixels again after drawing new frames with 2D, WebGL,
WebGL 2, WebGPU and VideoFrame. It also checks that the renderer survives
worker termination with cleanup pending.

`probe_webgl` draws a depth- and stencil-tested triangle in eight tabs
using WebGL 1 and 2. Compare the process footprint after 14 seconds
with the CPU time and second animation frame across 24 tab switches.
An untimed cycle checks the first frame after returning and verifies
that a preserved drawing buffer kept its pixels. The probe also draws
while hidden and checks that the GPU process stayed alive.
The `Readbacks` case performs the first read, copy, resize or partial
draw in a hidden page so that showing the tab cannot mask an error in
restoring its buffers.

`probe_external` launches the same test app four times with fresh profiles
and a single local URL on its command line. It times the request and load
from before Launch Services starts the browser. The first launch of the
test copy can take longer in the macOS loader, so it has its own stage.
The test harness hides the app, which can postpone
painting indefinitely. In that case the probe records the load, selects
the test tab and reports the time from selection to two animation frames
separately. Only initially visible pages report startup FCP.

The longer local workloads use the bundled filter lists and skip Chromium
component downloads in their disposable profiles. A fresh profile can
otherwise install several components during the idle measurement. Compare
these numbers separately from profiles that have already received updates.

For idle CPU and wakeups use `probe_workloads.Hidden.test_sites`. It
leaves the hidden shell's test drawing mode off, takes a 20-second
settling sample and a separate 30-second quiet sample across 20 static
sites. Both use the macOS process ledgers without polling DevTools.
Compare intervals with no process changes. CPU percent refers to one
core and the energy estimate covers CPU work only. A visible window's
display and GPU energy are outside this measurement.

The strip probe separates add, select and close notifications from full
snapshot requests. The latter read all rows 24 times each with 16, 160
and 480 native Start tabs, then repeat with a group in the large window.
The native trace measures construction of the snapshot. The request
time also includes transport, serialization and parsing in the harness.

The Control-T probe starts 20 fresh gestures each in windows with 4 and
164 tabs. It reports synchronous key handling separately from time until
the selected card appears in the accessibility tree. Each gesture starts
from a loaded page and ends with Escape so the next one must check the
live editing mode again.

The closed-tabs probe opens 50 live sites, returns to the first one and
closes the other 49. It repeats that cycle three times on the same hosts
before a final sample one minute after closing. All pages must load and
the original document must stay live. Set `MERLIN_CYCLE_TABS` and
`MERLIN_CYCLES` to change the workload.

The navigation probe times the first request separately from document
load and paint. The overlay probe samples a static page and five drawn
windows after idle. It paints a distinct colour in each and checks every
screenshot. The preview probe traces 32 switches across
four static pages and checks that a changed page updates its JPEG.
The history probe visits six sites in each of seven tabs. It records
the number of restored documents at each step back and forward using
`pageshow.persisted`. A reload from the HTTP cache counts as a miss.
The reported latency ends at `pageshow`, and `shown` waits another
two animation frames.

The font probe opens ten separate local sites with mixed scripts,
emoji, ligatures and two fonts from the pinned Blink tests. It records
the footprint before checking layout widths, canvas text metrics and
the screenshot on return. Compare both digests across runs on the same
Mac with the same fonts, browser zoom and display scale.

The last three commands need the pinned Chromium source tree. The sources
probe loads four bundles into each of ten separate sites and leaves their
functions uncalled. It measures footprint and CPU over 52 seconds of idle
time, then checks the byte length of each restored function. Its switch
time measures page visibility. Its read time includes converting all four
functions back to UTF-8.

The sites probe opens ten web apps, each on a separate hostname. It
changes sections on two news pages, exercises the charts and editors
and loads four TodoMVC apps. It samples memory for a minute and verifies
that each tab can still display its page when revisited. Both this and
the sources probe use Speedometer fixtures in custom Merlin workloads.

BrowserBench runs the checkout's Speedometer, JetStream and MotionMark
suites locally.
Compare scores only at the same viewport, device scale and display refresh
rate. The accompanying process-tree samples are spaced one second apart
for Speedometer and six seconds apart for JetStream and MotionMark.
They exclude the last interval when the suite may already have finished
and can miss short peaks. Only the six-second score poll runs page JS.
CPU time, CPU energy estimates and wakeups cover the interval between
the first and last retained samples. Check the duration and process
changes before comparing these values. They exclude the beginning and
end of the run and do not measure total device energy.

With depot_tools on `PATH`, the desktop memory probe runs Chromium's
`memory.desktop` benchmark through Telemetry. It uses six local rendering
stories and one that creates 1,000 Web Workers in sequence. The test
launcher keeps Merlin in the background with the same disposable app
preferences and test library as the other probes. Telemetry requests
garbage collection before measuring all-process private footprint.
Keep these readings separate from the normal browsing measurements.
After measurement the probe checks the viewport and visibility of each
story. It verifies movement on the animated pages, completion of all
1,000 workers and a full-size drawing buffer for WebGL, canvas and blur.
Both builds draw while hidden through the shell test switch. An old
build can size the canvas before layout finishes. The probe logs each
size mismatch and retries only those stories in fresh profiles, up to
five attempts. It uses the most frequent regular window size and scale
as the target for retries, even when the first story was the outlier.
Fullscreen video can have its own geometry. A mismatched canvas never
contributes a memory score.
Each result includes the available process breakdown in MiB. Start a
fresh comparison if older logs lack viewport or activity data.

If one build repeatedly creates 100 × 100 drawing buffers while leaving
Start, set `MERLIN_TELEMETRY_ATTACH=1` for **both builds**. Each tab first
opens a small, local HTML document and waits for a visible page view
larger than 100 × 100. Telemetry then navigates to the original story.
This measures memory after an initial navigation and does not measure
cold startup. The same size and activity checks still apply. The paired
driver rejects a mix of direct and prepared runs, including on resume.

To include the GIF story, download the Chromium fixtures once. The
probe checks the file against the pinned source tree and verifies that
the image loaded. Set `MERLIN_TELEMETRY_MEDIA=1` to also try the fullscreen
video. The probe excludes the video score if the hidden test window
cannot enter fullscreen or the movie fails to play.

```bash
download_from_google_storage -b chromium-telemetry -d "$CHROMIUM_SRC/tools/perf/page_sets/trivial_sites"
MERLIN_TELEMETRY_MEDIA=gif scripts/run_e2e_tests.sh probe_desktop_memory
```

For a paired comparison, supply two assembled apps and a new output
directory. The driver alternates which build runs first in each round,
checks executable UUIDs, story coverage and display settings, then saves
the raw logs and a `paired.csv`. It reports each build's median and how
many same-round pairs improved. A higher suite score or a lower memory
reading counts as an improvement. Use `--only web` or `--only tm` to
run just BrowserBench or Telemetry.
If a run stops partway through, rerun the same command with `--resume`.
The driver checks the two binaries and completed results, keeps partial
logs for diagnosis, and reruns the interrupted group. Use a fresh directory
if the display, power source, benchmark inputs or builds changed.

```bash
MERLIN_TELEMETRY_MEDIA=gif python3 tests/e2e/compare_standard.py \
  /path/to/baseline/Merlin.app /path/to/candidate/Merlin.app \
  target/browser-comparison --rounds 4
```

## Bookmark idle, typing and imports

Run these probes separately from builds and other benchmarks. The runner
copies the selected app and uses disposable profiles.

```bash
MERLIN_E2E_DOMAIN_SUFFIX=idle scripts/run_e2e_tests.sh probe_bookmark_idle
MERLIN_E2E_DOMAIN_SUFFIX=efficiency scripts/run_e2e_tests.sh probe_efficiency
```

The idle probe keeps 320 bookmark labels and varies the number of unique
URLs around the old 300-entry cache boundary. It checks that a large folder
settles within 10 percentage points of the small-folder CPU control.

The typing probe sends two sets of 40 letters per tab count and verifies
every character. It records window revisions, key round trips, process
CPU and wakeups, plus 80 separate snapshot requests. Time pairs give
the median and p95 in milliseconds. CPU percentages use one core as 100%.
The process energy ledger excludes the display and other device costs.

The import probe adds five batches of 20 local URLs and measures request
count and summed physical footprint after three seconds. It also checks
that selecting a deferred page loads just that page. A page already
loaded before selection has no new request to time. Use the import time
and first-selection time together to understand how much work moved.

## Download-history performance

Run the snapshot probe against a specified assembled app.

```bash
MERLIN_APP=shell/target/assembled/Merlin.app MERLIN_E2E_DOMAIN_SUFFIX=downloads \
  scripts/run_e2e_tests.sh probe_download_snapshots
```

The probe seeds 5,000 completed downloads from one real local download in its
own profile, relaunches, verifies the ten most recent results and reads 300
window snapshots. Its JSON result gives the median and p95 round-trip time
over browserctl and browser-process CPU milliseconds per snapshot. It also
removes the newest item and verifies its replacement. A second measurement
alternates pause and resume on a paced local download. Each timed update
includes the action and a snapshot with the new state. The probe verifies
row order after every change and checks that the file finishes. Set
`MERLIN_PROBE_DOWNLOADS` and `MERLIN_PROBE_SNAPSHOTS` to vary the workload.
Use separate E2E domain suffixes for concurrent runs. For a timing comparison,
repeat on the same machine and append `--allow-other-build` when measuring
a known earlier build. The runner records each build's commit and binary UUIDs.

## Sign-in fixtures

Run `scripts/run_e2e_tests.sh test_signin` to exercise Chromium sign-in. A
local provider redirects a popup back to the requesting site. The opener
checks the callback’s origin, window and state. A second test registers and
uses a resident passkey on localhost with Chromium’s virtual authenticator.

## Profile retention across releases

Set both app paths to absolute paths to app bundles from the respective disk images.

```bash
MERLIN_APP=/path/to/previous/Merlin.app MERLIN_UPGRADE_APP=/path/to/candidate/Merlin.app \
  MERLIN_E2E_DOMAIN_SUFFIX=upgrade scripts/run_e2e_tests.sh --allow-other-build probe_release_upgrade
```

The probe saves a URL bookmark, a credential in Chromium’s test keychain, a
login cookie, history, two workspaces and a custom scroll distance. It quits
the previous version, replaces the runner’s temporary app and reopens the same
profile. It checks the restored tab, saved data and actual scroll behavior.
The macOS login keychain and system permission prompts have separate checks
in the [installation qualification record](../../docs/install-qualification.md).

## Mixed-engine session restore

```bash
MERLIN_E2E_DOMAIN_SUFFIX=mixed scripts/run_e2e_tests.sh probe_mixed_restore
```

This probe opens five Chromium and five WebKit pages on localhost, then
quits with a WebKit tab active. It checks all ten restored addresses in order
and verifies that the four background WebKit pages wait for selection before
making a request. Its JSON records the time from relaunch to the active
page’s DOMContentLoaded event and the activation time for each deferred page.
The app runs hidden in the E2E harness.

## Blocker memory

```bash
MERLIN_E2E_DOMAIN_SUFFIX=blocker scripts/run_e2e_tests.sh probe_blocker_residency
```

The probe compares the same local page with default filter lists active, global
blocking off with those lists selected, and blocking on with no lists selected.
Each configuration runs twice in reverse order on the same warmed disposable
profile. It checks the effective blocker settings and reports the browser
process and total physical footprint across all identified app processes.
The measurements use three samples per launch with automatic list updates off.

## Soak

```bash
MERLIN_SOAK_CYCLES=600 scripts/run_e2e_tests.sh probe_soak
```

Each cycle opens five tabs, each with its own favicon, switches through
them, navigates the first twice and closes the rest (60 cycles by default).
After ten warm-up cycles it reads the browser process's physical footprint,
where the shell draws, at every tenth of the run, and fails if the second
half still grows by 8 MiB or more per hundred cycles. Its JSON lists every
reading.

## Key latency

```bash
scripts/run_e2e_tests.sh probe_keys
```

Twenty times, `background_app.m`'s `latency` hands `:` to the page as AppKit
delivers a key, waits for a field the shell draws to take keys, hands it `x`
and waits for `x` to show in the field. It prints the medians and p95s of
both steps, timed on the main thread, and fails only if a press never reaches
the field. The shell's view answers for its focused field, as text input
clients do.

On GPUI the probe also holds Control across twenty Tab presses. It measures
how long each press takes to highlight the expected card in the window's
accessibility tree. The first preview is reported separately from subsequent
steps. Missing a selection fails the probe.

## Limits

- **The A key can't be sent.** Its macOS key code is 0, which DevTools reads
  as "no native code", so the event skips Merlin. Tests use other letters, and
  hint tests set `hint_chars = "sdfjkl"`.
- **DevTools only sees the web page.** The window tests use the GPUI
  accessibility tree to inspect shell controls and AppKit events to
  exercise focus and shortcuts. Other tests can run commands through
  browserctl and inspect the state returned by `window.snapshot`.
- **Labels typed within a couple of milliseconds of `f`** arrive before the
  page's hints are collected and are dropped, so hint tests pause 150 ms after
  `f`. 20 ms was always enough when measured, well below how fast people type.

## Coverage

| Module | Covers |
|---|---|
| `test_keys` | Typing in fields and rich editors is never a command; Esc; counts and sequences; unbound keys reach the page; Insert and Passthrough; inner scroll panels; `H`/`L`; `gu`; `]]`/`[[`; marks, and a mark whose page answers after a tab switch keeps that page's address; macros |
| `test_shortcuts` | GPUI keyboard focus after Return on New Tab and in the pop-up, Command-S, Command-T, Command-K, repeated Control-Tab, Control-Shift-Tab, Control-T, preview selection by arrow keys, Return, Escape, clicking a card, rapid cycling, the vertical layout and the three Control-Tab timing settings in General |
| `test_hints` | `f` follows, `F` opens in the background, a field hint enters Insert, `gi`, Esc cancels, hints in same-site and cross-site frames; an `F` answered after a tab switch opens nothing |
| `test_tabs` | `t`, `d`/`u`, `J`/`K`, `gp`, `:vsplit` with both halves visible, `<C-w>w`, `<C-w>o`, background tabs hidden |
| `test_config` | Bindings, `[unmap]`, `scroll_step`, a bad line keeps the rest, aliases, `passthrough_sites`, `modal_browsing = false` |
| `test_workspaces` | browserctl `ping`, `open`, `tabs`, `focus`, `current`, `selection`, `command`, refusals, socket permissions; saved spaces: save with splits and without favourites, open in the same window as a space of its own and shown again rather than copied, `list`, `here`; autosave after a group is made, renamed, recoloured, collapsed or ungrouped, a pin or unpin, a split undone, and a window closed (`:browser close-window`) 0.5 s after a change |
| `test_editor` | `:edit` writes back with an ordinary input event, the editor receives the field's text, password fields never leave the browser; a save written a piece at a time reaches the field only whole; an editor that exits 1 at once ends the edit with an error and no watch; closing the window mid-edit keeps the file and another window says where |
| `test_adblock` | Ad requests blocked before the network, generic cosmetic filters, per-site toggle |
| `test_groups` | `:group` starts a named group and joins one by name, `:ungroup`, pinned tabs stay out (browserctl `tabs` reports each tab's group) |
| `test_peek` | `:peek` and `gf` open a floating page without a tab; Esc closes it, Cmd-Return keeps it as the next tab, a tab switch closes it |
| `test_auto_pip` | Opt-in (`MERLIN_E2E_PIP=1`). A video playing with sound floats when its tab or browser window goes out of sight and returns with it, in Chromium and WebKit. The tests also cover the WebKit source position during the handoff, visible split panes, paused or muted video, manual PiP and the setting |
| `test_translation` | When a page is offered a translation and when it isn't (its language, closed, never on a site, never a language), and a language that doesn't download. With `MERLIN_E2E_MODELS`, a real one: the download, the page, what is scrolled to, the next page of the site, a reload, and the original back, in Chromium and WebKit |
| `test_translation_page` | The script in the page, with a stand-in for the translator: words change and nodes don't, links and bold go where the translation has them, answers can't add markup, what the page adds later, and the original back exactly |
| `test_restyle` | Restyle from the page controls and from the sidebar's site panel: colour, dark, font and size, kept after a reload and on that site alone, off and on, Start over and Undo |
| `test_compact_field` | The field for a compact window: suggestions, what Return opens, Escape and the shortcut again, Open in Merlin; the bar of a window a page opens; the interface carries on when something takes the keyboard while suggestions are open |
| `test_pinned_links` | Links from a pinned tab: to its own site stay, to others open a tab |
| `test_open_again` | An address that is open already: Return and Command-Return, either way round |
| `test_shell_api` | The shell's bridge through `shell-call`: calls and their errors, requests answered by their reply (bookmark folder and export, an export that fails), downloads listed; a suggestion opens only while Chromium's list still has that row's address at its index, and only for the latest query; three options set at once all land in `config.toml`, and a whole-file save from an older revision is refused; Settings' browserctl switch closes the socket; refused without the test switch |
| `test_address` | The address and security the snapshot gives the address field, from Chromium's formatter and security state: user names dropped (`accounts.google.com@evil.test`), ports kept, lookalike hosts left in punycode, international and right-to-left hosts, IPv6, long hosts; `insecure` for http, `internal` for Merlin's pages, and `dangerous` for an expired certificate before and after proceeding past its warning, in the site panel too (`fixtures/expired.test.*`, a throwaway certificate that expired in 2024) |
| `test_chromium_windows` | What Chromium would answer from a window anchored to its own browser window, which Merlin's isn't: an address sent in a form leaves the browser running, and pages find no USB, HID, serial or Bluetooth device to ask for, with features named on the command line too |
| `test_site_panel` | The site panel's ad-blocking line and button from the blocker's real state: on, off everywhere (no site toggle, a way to Settings), off for the site, and still loading (`--merlin-test-adblock-hold`, test-only: rules never load and pages load unblocked); its answer toggles the site it was opened for and reloads only that tab, only while it shows the same page, after a tab switch or a navigation |
| `test_downloads` | Every download action the shell sends, on downloads the fixture server holds in each state: pause and resume (also by `:browser download-pause`), cancel, retry after the connection drops, forget, and the refusals of each. Opening and showing a file put windows in front, so they run only with `MERLIN_E2E_DESKTOP=1` |
| `test_library` | The Library's lists under the pointer: several visits picked and removed at once and brought back with Undo; a visit swept away, and one not swept far enough that springs back; a visit opened; the visits of a day counted and read in one go; a removal settled by closing the window; typing in the search of downloads; bookmarks: folders walked into and out of, a bookmark dragged into a folder and out again, and to another place, above a folder that comes first too |
| `test_notices` | What Merlin says by itself: the note at the first start after an update (`lastVersion`), which comes once and waits for the window to be in front; with "Warn before quitting" on, Command-Q let go early quits nothing and held long enough does; a note waits for as long as it is pointed at |
| `test_details` | The tab row under the pointer: Escape puts a dragged tab back, a dropped link opens behind the page; the tab previews with the keyboard; split view: a click makes a side the active one, the divider moves and, pushed far enough, ends the split; the player mutes its tab and winds its track; find in page tells where a match will be once the page rests; a link opened behind brings its words; a page with the whole screen is named and left (opt-in, `MERLIN_E2E_FULLSCREEN=1`, it takes the screen); Settings: a pop-up takes a choice by click, arrow keys and Escape, a shortcut is recorded as it is pressed |
| `test_sidebar_tiles` | Favourites and tabs across both layouts: even tiles, an offset last row, one selection; a favourite held over another makes a folder, whose tile opens and closes it, beside the folded sidebar too |
| `test_webkit` | Tabs shown in WebKit (fixture hosts on `*.localhost`, routed by the test bundle’s `MerlinShell.siteEngines` preference; the server tells WebKit's requests by their user agent): a routed site shows in WebKit in the same tab while Chromium's page leaves it, and other sites stay in Chromium; private windows open together share WebKit's cookies, the last private window to close ends the session, and normal windows never see private cookies; icons: a normal page's is cached in WebKit's own icon folder and never the app's shared URL cache, a private page's leaves no file in either, and no icon fetch sends or keeps a cookie; `privacy.clearData` clears cookies in both engines, a single site's in both while other sites keep theirs, refuses bad requests, and the site panel's "Forget this site" asks and then forgets; a WebKit tab's own address and title reach browserctl `current` and `tabs`, a bookmark, `:yank url`, a workspace (`"engine": "webkit"`) and its reopening, and session restore after quitting (`Merlin.restart`); hints, find, `:edit` and the outline refuse rather than act on Chromium's hidden page; a navigation browserctl starts behind a WebKit page shows even on the page before's site, a same-site `window.open` keeps a working `window.opener` (WebKit test instances let pages open windows without a click, since tests can't click them) and another site's opens a tab |
| `test_identity` | Chromium's own pages (passwords, settings, extensions, certificates, version) and error pages never say Chrome. Their styling stays Chromium's, a limitation in the README rather than a failing test |
| `test_defaults` | Lean defaults read from the running browser: blank new tabs, no AI Mode entry, Ctrl-Tab to the last tab used (`chrome://prefs-internals`); Memory Saver on, no on-device AI model, no background mode (`chrome://local-state`); Gemini, Lens, Help me write, Cast and the built-in AI APIs off (`chrome://version`'s command line, and the APIs absent from pages); no field trials or variations seed; no hidden Tab Search or prewarmed search page. `--modal-browser-upstream-defaults` turns the features back on |
| `test_private` | Private windows: their pages never reach history, a workspace or its autosave; browserctl `tabs`, `current`, `selection` and `command` answer for the normal window while a private one is in front |
| `test_space_data` | Dedicated Spaces isolate cookies and reject invalid profile paths. The Password Manager’s Add dialog saves distinct fixture logins for the same origin in Home and Work using the mock keychain. Closing Work, quitting and reopening it preserves its cookie, bookmark folder and login. Deleting its profile removes its password store and preserves Home’s login after relaunch. A separate case cancels deletion with an unsaved form and retries successfully. |
| `test_session` | Session restore after quitting, with a pinned tab, and no private tab; after Merlin ends as a crash does (`kill -9`), the shell asks "Restore your tabs?", restores on Restore and opens nothing on Not now |
| `test_prompts` | A site permission (window management, each test on a `*.localhost` site of its own, since an answer stays with the site) allowed, blocked and dismissed through `permissions.answer`, with the page's own result and permission state; answers too soon, with an unknown action or to a closed prompt refused; `confirm`, `prompt` (typed answer through `prompts.update`) and `alert`; afterwards the field that had focus keeps it and Normal-mode keys act again; a site's question for a name and password (`/members`): what is typed can be shown and hidden, and a pair the site refuses is said so |
| `test_external_links` | A clicked HTTP link redirects to `webcal:` and shows the native external-app confirmation while the original tab stays usable. Uses the Mac's registered calendar handler and exits without accepting the prompt. |
| `test_input` | Input methods: keys an IME takes (`Process`), its marked and committed text and its Esc never run a command or leave Insert; dead keys (Option-E, E) reach the page in Normal mode, mid-sequence and in a field; focus from the page to the palette and back (a page key closes it and acts), to a field and back, and `:` typed in a field |
| `test_crash` | A renderer crash (`Page.crash`): the tab says so and keeps its address, other tabs keep working, and after a reload (the shell's button or `:reload`) keys and hints work again; the GPU process ended with SIGKILL comes back, ends no page, and keys, hints and drawing carry on |
| `test_new_tab_pointer` | The pointer crosses every new tab design, and presses Echo's tulip, with the page's motion playing: `background_app.m`'s `front` has the instance take itself for the app in front, where every other module sees the page still. The browser carries on and the interface is never rebuilt |
| `test_interface` | A window's interface failing (`test.shell`, shell-call only): a failure while drawing reaches its error boundary, which Chromium logs, and `shell.reloadWindow` (Reload Interface) gives the window a new root with the same tabs, which then answers keys; a reload of every window's interface brings each back with its tabs; a panic from a timer, outside drawing, rebuilds every window instead of ending the browser |
| `test_tab_strip` | Tabs across the top under the pointer (`MERLIN_E2E_POINTER`, test-only: hit tests, posted presses and a pointer of the instance's own in `background_app.m`): the empty strip after the last tab, between tabs and above them is the window's drag region, not a tab, and a press there selects nothing while a press on a tab selects it; a tooltip or tab card whose control the pointer crossed before it was measured never opens, and one under a resting pointer opens and goes when the pointer leaves |
| `test_adblock_states` | The ad blocker with rules of its own (`--merlin-test-adblock-rules`): off in Settings and back on, no lists, a list that fails to load (degraded, pages load, the site panel says why); while its rules load, requests wait for them, go ahead after two seconds, and a burst of 6,000 all settle with none ahead of the rules. The queue's fail-open past 2,048 waiting requests is out of a page's reach and untested |

### Not ported

Tests of the deleted Views surfaces (toolbar, tab bar, palette widget,
which-key, status pill, find bar, popovers, snapshots) have no equivalent
here. The shell's surfaces need a dev harness inside the shell (as Ardia has) to
be tested end to end. Preferences only readable inside Chromium are read
from Chromium's own pages instead (`test_defaults`).
