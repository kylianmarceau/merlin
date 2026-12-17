# GPUI port: the 0.5.36 baseline

The React Native shell's numbers that each GPUI gate is compared with
(plan, section 9). Measured with `scripts/final_bench` on the maintainer's
16 GiB M2, the assembled 0.5.36 app (`apps/browser/build/qualified-release`,
commit `228355d6`), local pages.

## Recorded runs

### 2026-12-05, on battery (`reports/gpui/0.5.36-battery`)

```sh
node scripts/final_bench/bench.mjs --suites release --browsers merlin \
  --merlin apps/browser/build/qualified-release/Merlin.app \
  --out reports/gpui/0.5.36-battery --launches 5
```

macOS 27.2.1, Low Power Mode off, battery power (82%).

| Measurement | Value |
|---|---:|
| Cold launch to first window | 571 ms |
| Warm launch to first window (median of 5) | 565 ms (p95 579) |
| Warm launch, shell content from process start (median of 5) | 456 ms |
| Memory at rest, welcome screen | 247.5 MiB |
| Memory at rest, after the New Tab entrance | 173.5 MiB |
| Idle CPU, welcome screen visible | 0.44% of a core |
| Idle CPU, New Tab visible | 0.50% of a core |
| Idle CPU, static page settled | 0.26% of a core |
| Tab switch, request to second frame (ten-tab pass, median of 12) | 20.5 ms (p95 27) |
| Memory with 10 tabs | 526.7 MiB |
| Memory with 100 tabs | 2,382.4 MiB |
| Tab open to first paint (99 tabs, median) | 76.7 ms (p95 114.6) |

### 0.5.36 release notes, AC power

| Measurement | Value |
|---|---:|
| Memory at rest, welcome screen | 249 MiB |
| Idle CPU after the New Tab entrance | 0.52% of a core |
| Memory with 100 tabs | 2,417 MiB |
| Warm launch to first window (median of 5) | 665 ms |

## How gates compare

`docs/TESTING.md` asks for AC power. The run above was on battery, so each
gate measures the React Native app and the GPUI app **back to back in the
same session and power state**, with the same command, and compares them
with each other; the tables above are the reference when that isn't
possible. Every gate's runs are added below.

## Gate runs

### Gate 1, 2026-12-09, on battery (`reports/gpui/gate1-gpui-short`)

The phase 1 spike (commit `c2c31a7`, assembled with
`scripts/assemble_app.py --shell gpui`) on the same engine build,
measured with the same release suite and one warm launch:

```sh
caffeinate -dimsu node scripts/final_bench/bench.mjs --suites release \
  --browsers merlin --merlin <assembled GPUI Merlin.app> \
  --out reports/gpui/gate1-gpui-short --launches 1
```

macOS 27.2.1, Low Power Mode off, battery power (about 46%).

| Measurement | 0.5.36 | GPUI spike |
|---|---:|---:|
| Warm launch to first window | 565 ms (median of 5) | 505 ms (one launch) |
| Warm launch, shell content from process start | 456 ms | 408 ms |
| Memory at rest, welcome screen | 247.5 MiB | 150.1 MiB |
| Memory at rest, after the New Tab entrance | 173.5 MiB | 166.9 MiB |
| Idle CPU, welcome screen visible | 0.44% | 0.44% |
| Idle CPU, New Tab visible | 0.50% | 0.46% |
| Idle CPU, static page settled | 0.26% | 0.26% |
| Tab switch, request to second frame (median of 12) | 20.5 ms (p95 27) | 20.5 ms (p95 42) |
| Memory with 10 tabs | 526.7 MiB | 522.5 MiB |
| Memory with 100 tabs | 2,382.4 MiB | 2,343.6 MiB |
| Tab open to first paint (99 tabs, median) | 76.7 ms (p95 114.6) | 65.5 ms (p95 97.8) |

Launch, idle CPU and the tab-switch median are no worse than the baseline,
so the gate passes. Three caveats:

- The spike draws much less than the React shell (no welcome film, a plain
  tab list and address field), so memory at rest and launch will rise as
  the interface is ported; each later gate measures again.
- The tab-switch p95 (42 ms) is one slow switch in twelve. Gate 6 measures
  it with five launches and the full interface.
- The React Native app could not be measured back to back today: the bench
  timed out waiting for its page beacon after the welcome screen, so the
  comparison is with the 2026-12-05 run above, also on battery.

Two earlier attempts (`gate1-gpui`, `gate1-gpui-awake`) stopped at the
second launch: the spike sometimes crashed as it quit, and the next launch
found no DevTools endpoint. The spike gave each browser window a runtime
subclass to route its input through GPUI. When Key-Value Observing had
already given the window a subclass of its own, ours sat on top of KVO's
and broke its bookkeeping, which crashed in KVO's setters and its dealloc
(`setOpaque:` as GPUI let go of the window, or `NSKVODeallocate`). The
shell now replaces the methods in Chromium's window class instead and
never changes a window's class. Replaying the welcome-only bench, the
spike crashed on quit in one of two runs before the change and in none of
four after it.

### Gate 5, 2026-12-11, AC power (`reports/gpui/gate5-rn`, `gate5-gpui`)

The release suite, five launches, React 0.5.36 (`/Applications/Merlin.app`)
then the packaged GPUI app (`dist/0.6.0-beta.1`, gpui104, the shell at
commit `e765e9c`), back to back:

```sh
caffeinate -dimsu node scripts/final_bench/bench.mjs --suites release \
  --browsers merlin --merlin <app> --out reports/gpui/gate5-<shell> --launches 5
```

macOS 27.2.1, AC power. React's first attempt (`gate5-rn-focusfail`) stopped
when its window lost the front during an idle sample; the table uses its
second, complete run, taken straight after the GPUI one.

| Measurement | Must | 0.5.36 | GPUI |
|---|---|---:|---:|
| Warm launch to first window (median of 5) | ≤ baseline | 649 ms (p95 692) | 624 ms (p95 652) |
| Warm launch, shell content from process start | | 551 ms | 537 ms |
| Memory at rest, welcome screen | ≤ baseline | 247.8 MiB | 787.2 MiB, see below |
| Memory at rest, after the New Tab entrance | | 171.2 MiB | 227.1 MiB |
| Idle CPU, welcome screen visible | | 5.3% | 10.0%, see below |
| Idle CPU after the New Tab entrance | ≤ baseline | 0.56% | 2.52%, fixed since |
| Idle CPU, static page settled | | 0.21% | 0.15% |
| Tab switch, request to second frame (ten tabs, median of 12) | ≤ baseline | 19 ms (p95 40) | 16 ms (p95 28) |
| Memory with 10 tabs | | 527.6 MiB | 548.4 MiB |
| Memory with 100 tabs | ≤ baseline + 1% | 2,362.5 MiB | 2,344.2 MiB |
| Tab open to first paint (99 tabs, median) | | 65.9 ms (p95 85.6) | 65.5 ms (p95 68.5) |
| Back to one tab, 5 minutes after closing 99 | | 304.1 MiB | 341.7 MiB |

Launch, tab switching and 100 tabs meet their targets. Two Must rows
didn't, and neither result stands as measured:

- **Memory at rest on the welcome screen** is a race in the bench, the same
  for both shells. The film ends about 14 s after launch and its Metal
  renderer (about 460 MB) is let go 10 s after it comes to rest, so the
  25 s the bench waited landed on the release: React's first attempt the
  same morning read 766.3 MiB on the same step, and on repeated launches
  both shells drop to about 185–205 MB between 20 and 25 s. The bench now
  waits 35 s. The welcome screen's idle CPU is the same race (the film
  still drawing).
- **Idle CPU after the New Tab entrance** was the address field's caret:
  each blink redrew the GPUI window, about 8 ms of main thread twice a
  second, where AppKit's caret blinks in its own layer. The caret now
  rests after ten seconds, as GTK's does, and a window in the background
  shows none (`dead186`; PARITY, "The text caret rests"). The bench samples
  20 s after the entrance, after the caret has come to rest.

A second pair with these changes (gpui106) stopped both times when the
benched window lost the front to the person using the Mac, as the bench
requires the front for its idle samples. Every attempt after that, on
an idle Mac too, ended at the first timed launch in a beacon timeout: the
window opened on `about:blank` and the interface never started. The
bench's copy is signed with the hardened runtime and a new bundle ID every
run, and it ran from `reports/` under Documents, where macOS held it
reading its own bundle's fonts until someone answered a privacy prompt
(its main thread sat in `getattrlist`; the same copy started at once from
the temporary folder). The bench now keeps its copies and profiles in the
temporary folder (`d3837ca`). The pair is to be run again on an idle
machine before Gate 5 is ticked.

Memory at rest after the New Tab entrance (+56 MiB) and back at one tab
after 100 (+38 MiB) are higher in the GPUI app; neither row has a target,
and both are left to measure again with the second pair.

### Gate 5, second pair, 2026-12-16, AC power (`reports/gpui/gate5e-rn`, `gate5e-gpui`)

The same suite on an idle Mac, React 0.5.36 then the packaged beta
(`dist/0.6.0-beta.1`, shell at `614b56e`, with the caret's rest), the
bench at `f3c2b1b`:

| Measurement | Must | 0.5.36 | GPUI |
|---|---|---:|---:|
| Warm launch to first window (median of 5) | ≤ baseline | 726 ms (p95 766) | 651 ms (p95 720) |
| Warm launch, shell content from process start | | 578 ms | 543 ms |
| Memory at rest, welcome screen | ≤ baseline | 251.9 MiB | 266.2 MiB |
| Memory at rest, after the New Tab entrance | ≤ baseline | 173.6 MiB | 220.1 MiB |
| Idle CPU, welcome screen visible | | 0.11% | 0.04% |
| Idle CPU after the New Tab entrance | ≤ baseline | 0.56% | 0.52% |
| Idle CPU, static page settled | | 0.23% | 0.22% |
| Tab switch, request to second frame (ten tabs, median of 12) | ≤ baseline | 22.5 ms (p95 40) | 24 ms (p95 27) |
| Memory with 10 tabs | | 529.5 MiB | 522.8 MiB |
| Memory with 100 tabs (two cycles) | ≤ baseline + 1% | 2,357.1, 2,382.9 MiB | 2,305.5, 2,307.2 MiB |
| Tab open to first paint (99 tabs, median) | | 62.7 ms (p95 82.6) | 65.4 ms (p95 66.3) |
| Back to one tab, 15 minutes after closing 99 | | 366.1 MiB | 304.2 MiB |

The welcome screen's race is gone (both near 250 MiB) and the caret's
rest brought idle CPU after the New Tab entrance under React's. Launch and
100 tabs meet their targets again.

Memory at rest does not: the GPUI app holds 14 MiB more on the welcome
screen and 46 MiB more after the New Tab entrance, as the first pair's
56 MiB did. It is all in the browser process, where the shell lives
(112.5 against 156.3 MiB on the New Tab page), and mostly while the window
is on screen: with the window behind others the same page measured 102.7
against 108.3 MiB. Once a page is showing, the gap is 10 MiB (126.0
against 135.8). The tab switch median is 1.5 ms over React's with a p95
13 ms under it; the first pair had GPUI 3 ms ahead, so it is within the
run-to-run spread, and is to be read again with the memory fix.

### Gate 5, third pair, 2026-12-16 (`reports/gpui/gate5f-rn`, `gate5f-gpui`)

The candidate with setup's poster let go (shell at `d6b0876`): warm launch
719 against 654 ms, idle CPU after the New Tab entrance 0.56 against 0.55%,
tab switch 20.5 (p95 26) against 18.5 ms (p95 28), 100 tabs 2,356 and 2,372
against 2,317 and 2,326 MiB. Memory at rest is still over: 251.1 against
271.1 MiB on the welcome screen, 172.6 against 221.1 MiB after the New Tab
entrance, all of it in the browser process.

GPUI's own window state at those readings (`MERLIN_BENCH_GPUI_STATE=1`)
says the window had parked its drawables (1 by 1, idle, nothing pending),
so the gap is not the drawable pool. It varies from run to run in the GPUI
app alone: the New Tab reading has been 175, 176, 193, 220 and 221 MiB,
where React's has stayed within 173 to 176.

### Gate 5, fourth pair, 2026-12-17 (`reports/gpui/gate5g-rn`, `gate5g-gpui`)

The candidate that flushes the transaction when it parks (`5064b0c`): warm
launch 733 against 662 ms, idle CPU after the New Tab entrance 0.57 against
0.55%, tab switch 23 (p95 28) against 20 ms (p95 27), 100 tabs 2,401 and
2,410 against 2,351 and 2,359 MiB, 15 minutes after closing 99 tabs 394.5
against 335.5 MiB. The welcome screen is now level, 250.2 against 252.0 MiB
(browser process 193.8 against 195.5). The New Tab page is not: 189.5
against 222.3 MiB, browser process 126.4 against 160.2. Short runs of the
same candidate with GPUI's window state written every second read it at
177.3 and 177.5 MiB, so the next runs check whether that writer is what
let the window park.

### Gate 5, fifth pair, 2026-12-17 (`reports/gpui/gate5h-rn`, `gate5h-gpui`)

The candidate at `820114e`, which marks a parked window's spent drawables
volatile:

| Measurement | 0.5.36 | GPUI |
|---|---:|---:|
| Warm launch, median (p95) | 763 ms (812) | 689 ms (755) |
| Memory at rest, welcome screen | 254.0 MiB | 257.4 MiB |
| Memory at rest, after the New Tab entrance | 173.0 MiB | 177.4 MiB |
| Idle CPU after the New Tab entrance | 0.52% | 0.54% |
| Tab switch, median (p95) | 18 ms (27) | 19 ms (27) |
| Memory with 100 tabs | 2,383.7 / 2,398.6 MiB | 2,332.9 / 2,338.7 MiB |
| 15 minutes after closing 99 tabs | 389.9 MiB | 334.9 MiB |

Key to field, `probe_keys.py` against the same package: median 29.7 ms
(p95 48.1), key to text 3.3 ms.

How the New Tab gap closed, from the runs in `reports/gpui/*-gpui-*`:

- With GPUI's state written only when a reading asks
  (`MERLIN_BENCH_GPUI_STATE=request`), the window had parked, 1 by 1 and
  7.4 s after its last frame, in every run, yet still owned two or three
  full-window drawables (42 MiB "owned unmapped" in `vmmap`) in about four
  runs in five. Flushing the transaction, waking the app after parking and
  detaching the display link did not change that.
- Marking the drawables volatile did: they no longer count against the
  app. Core Animation drew into four to seven distinct surfaces before a
  park although it hands out three at once, so the renderer remembers
  their IDs, not the last three, and keeps them across parks.
- The frame on screen has to stay: emptying it turned the parked window
  magenta.

What is left at New Tab, by region against React's: the frame on screen
(IOSurface, 14 MiB) and about 5 MiB of Metal resources, where React keeps
about 15 MiB of Core Animation backing ("Untagged" and "CoreAnimation").
On the welcome screen the settled readings were 253.7 to 258.0 MiB across
short runs; the higher ones had redrawn about 31 s after launch and kept
about 4 MiB more of the allocator's heap.

`test_extensions` cannot start on this Mac at the moment: its copy, run
from the temporary folder, blocks in `open()` on the fixture's
`manifest.json` under `~/Documents`, waiting on macOS's privacy check for
the Documents folder, which a background test app never shows. The other
221 tests pass (15 skipped).

### Gate 5, sixth pair, 2026-12-17 (`reports/gpui/gate5i-rn`, `gate5i-gpui`)

The candidate at `322a6e2`, packaged as `dist/0.6.0-beta.1` (ad hoc, a
local test). Since the fifth pair it keeps a large bundled picture only
in the window's atlas once drawn, and parking a window for idleness marks
the atlas volatile as well as the spent drawables:

| Measurement | 0.5.36 | GPUI |
|---|---:|---:|
| Warm launch, median (p95) | 791 ms (827) | 704 ms (705) |
| Memory at rest, welcome screen | 250.7 MiB | 222.4 MiB |
| Memory at rest, after the New Tab entrance | 175.1 MiB | 173.8 MiB |
| Idle CPU after the New Tab entrance | 0.69% | 0.54% |
| Tab switch, median (p95) | 20 ms (27) | 19.5 ms (42) |
| Memory with 100 tabs | 2,385.1 / 2,397.0 MiB | 2,329.5 / 2,337.9 MiB |
| 15 minutes after closing 99 tabs | 394.0 MiB | 327.6 MiB |
| Tab open to first paint, median | 72.5 / 76.2 ms | 61.3 / 61.8 ms |

Key to field, `probe_keys.py` against the same package: median 28.8 ms
(p95 43.3), key to text 2.4 ms.

Every Must row of the plan's section 9 holds in this pair. Two hold
narrowly: memory after the New Tab entrance by 1.3 MiB, where short runs
of the same build read 172.6 to 175.2 MiB, and the tab switch median by
half a millisecond, with a slower p95 (42 against 27 ms).

What changed at rest, from `vmmap` in the short runs (`reports/gpui/pic-gpui-*`,
`atlas-gpui-*`):

- The welcome screen held its snowfield (1920 by 1080) and the setup
  film's poster both decoded and in the atlas, about 14 MiB twice. The
  picture cache now keeps a stand-in with the same ID and size and no
  pixels, which decodes again only for a window that has not drawn it.
- A parked New Tab window's atlas (3.1 MiB of Metal textures) and 0.8
  MiB of other GPU memory no longer count; the textures are made
  ordinary again before any use. Forcing the system's side (the atlas
  emptied at park) redraws the window from scratch, matching an
  ordinary run within 6 of 255 in every pixel.
- What is left at New Tab is the frame on screen (14 MiB), against about
  15 MiB of Core Animation backing in React's, and the allocator's heap,
  about 1 MiB over React's and varying as much between runs.

`test_extensions` now loads its fixture from a copy in the temporary
folder, and passes.

**Key press to field** (`tests/e2e/probe_keys.py`, twenty presses, `:` at
the page to the command field taking keys, then a key to it showing):

| | 0.5.36 | GPUI (gpui106) |
|---|---:|---:|
| `:` to the field taking keys (median, p95) | 128.1 ms, 204.5 | 35.4 ms, 36.9 |
| A key to showing in the field (median, p95) | 5.0 ms, 27.4 | 3.7 ms, 19.2 |

No key went astray in either shell. Writing the probe found a crash in
GPUI's text input (a NULL `actualRange` written through), fixed in
`5964e04`.

**Soak** (`tests/e2e/probe_soak.py`): see STATUS, Phase 5.
