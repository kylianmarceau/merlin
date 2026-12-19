# Runtime measurements, 19 December 2026

Merlin kept all 20 test sites live in **780 MiB** after a round of tab
switches, down from **858 MiB**. The largest savings came from avoiding work
before a page is needed. A clean restart retained all 20 tab entries and
loaded two documents within 14 seconds. The baseline loaded all 20.

## Memory

The main comparison used two passes per build, before and after the
optimizations through `2c33b03`. A follow-up build at `a83b887` also
prepares a renderer when the user types a URL. The address and 50-page
tests below include this last change.

Each entry below is the mean of two runs. Each run used the median of three
process-tree physical footprint samples, approximately 200 ms apart.
Counts include the spare renderer. These rows describe separate workloads
and their savings cannot be added.

| Workload | Before, MiB | After, MiB | Change |
|---|---:|---:|---:|
| Initial explicit blank page | 197.8 | 196.6 | −0.6% |
| Same window plus 19 native Start tabs | 484.1 | 202.2 | **−58.2%** |
| 20 live sites after loading | 857.5 | 764.6 | **−10.8%** |
| 20 live sites after visiting each again | 857.7 | 779.5 | **−9.1%** |
| GPU process alone at that point | 244.9 | 168.4 | −31.3% |
| 20 restored tabs at 14 s | 642.7 | 277.4 | **−56.8%** |
| Six windows with explicit blank pages, forced drawing | 541.1 | 548.1 | +1.3% |

The empty-tab test went from 21 renderer processes to two. Both builds
used **21 renderers** with 20 live sites. Process sharing and site isolation
settings were unchanged. The cache policy accounted for most of the
difference in GPU footprint in the earlier isolated experiments. The
combined runs here do not isolate causal effects.

The restored foreground page painted at 776 and 781 ms before, and at
881 and 725 ms after, timed from relaunch after clean shutdown. Results
vary too much to claim a faster restart. Unopened pages can require a
network request on first selection. Disabling Memory Saver restores normal
background warmup. The cold-tab budget applies to ordinary, eligible web
pages after clean shutdown. Crash recovery and protected pages have separate
rules.

In a separate run without forced shell drawing, six hidden blank windows
settled at 341.6 MiB before and 340.0 MiB after. Closing five left 172.3
and 171.1 MiB respectively. This is only one pair. Occlusion matters more
than the difference between builds here.

### Closing 49 of 50 tabs

This follow-up used one fresh profile per build. All 50 sites painted,
each on a distinct local hostname. Each build had 51 renderer processes
at peak and two after closing the other tabs.

| Process-tree footprint | Before, MiB | Final, MiB |
|---|---:|---:|
| One live site | 295.1 | 286.8 |
| 50 live sites | 1,527.7 | 1,434.4 |
| 5 s after closing 49 | 336.8 | 335.0 |
| 60 s after closing 49 | 349.6 | 323.3 |

The final build was still 36.5 MiB above its initial footprint after a
minute. A Chromium memory dump taken after the last sample reported 69.4
versus 41.6 MiB of live browser-process allocations under `malloc`.
The difference between allocator size and live allocations was about
36 MiB on both builds. A single cycle cannot distinguish persistent
caches from a leak. I left allocator reclamation to Chromium.

### Pressure and waking

On this 16 GiB Mac the proactive budget starts above 42 live web pages or
2 GiB estimated private page memory. It reserves six recently used pages,
waits 20 minutes in ordinary conditions or 10 under pressure and checks
Chromium's discard protections. This is a soft budget. The normal timer
starts when a changed window has more than six tabs, then considers all
windows. Keep Tab Awake applies during the current session.

After ten minutes with ten loaded tabs, I simulated moderate pressure while
the machine was also busy compiling. Six tabs were asleep 51 seconds later.
Footprint went from 430.3 to 319.5 MiB. The active and pinned tabs stayed
live. Chromium also makes independent urgent discards. Merlin's proactive
pass can sleep at most three in one batch, so these savings cannot be
attributed to that pass alone.

The hidden test window selected a discarded tab without waking its page.
I reproduced that behavior manually on both builds. A separate visible
window in the optimized build woke all five manually slept pages. Each
requested the document again, reported a previous discard, painted, and
showed all 64 cards. This verifies recovery on the test pages. It does
not measure reload cost on slow networks or verify a full day of use.

## Responsiveness

Times include test transport except for Chromium presentation feedback and
the shell's own startup markers. Each pair is the median and the nearest-rank
95th percentile of the pooled observations. Small differences in these
short runs should be interpreted cautiously.

| Measurement | Samples per build | Before, ms | After, ms |
|---|---:|---:|---:|
| Create Start tab to appearance in the tab list | 38 | 7.39 / 22.28 | **5.21 / 7.43** |
| Navigate directly from a Start tab to first contentful paint | 12 | 48.35 / 587.84 | **68.30 / 688.45** |
| Switch through 20 sites to second animation callback | 40 | 16.88 / 30.87 | 16.86 / 33.39 |
| Chromium presentation, most recent four tabs | 56 | 16.70 / 23.04 | 15.33 / 23.30 |
| Chromium presentation, most recent seven tabs | 56 | 15.67 / 24.03 | 19.06 / 25.83 |
| Open window to appearance in the window list | 10 | 48.80 / 72.08 | 54.57 / 67.19 |
| Additional window root creation to shell content callback | 10 | 14.55 / 21.70 | 13.55 / 21.10 |

**Deferring the renderer moves work to the first direct navigation.** Its
median first paint increased by about 20 ms. The high percentiles for 12
observations are maxima. They include the first site opened in each fresh
profile. The 20-site test, which created tabs directly with URLs, had
average per-run median first paints of 60.91 and 61.42 ms. Its corresponding
load-event times were 10.41 and 10.70 ms.

### Address bar

In a separate test the shell received a complete local URL as one
suggestion query. The test waited 400 ms and sent Enter. The timings
below start at Enter and end at first contentful paint. Each build
ran two sets of 12 navigations after a warmup page.

| Build | Median, ms | 95th percentile, ms |
|---|---:|---:|
| Baseline | 52.18 | 68.97 |
| Lazy Start | 112.92 | 128.99 |
| Lazy Start with URL preparation | 68.80 | 80.88 |

The final build starts the tab's own renderer for input of at least
three bytes containing a dot or slash. This recovered 44 ms of the
median delay. The remaining penalty was about 17 ms. The two versions
were built at different times. A native test overlapped the start of
one intermediate run. Actual typing, pasted addresses followed by
immediate Enter and searches can produce different results.

There is a memory tradeoff when a draft is abandoned. With one loaded
site and ten new tabs, the final build used 250.9 MiB and two renderers.
Entering and cancelling a plain word in each left it at 259.3 MiB and
two renderers. Entering and cancelling a URL in **each** tab raised it
to 375.5 MiB and 12 renderers. All ten tabs still showed Start with no
back entry. The baseline ended at 394.8 MiB and 12 renderers.

### Longer tab rotations

Chromium reported successful presentation for every measured switch.
It used saved frames on
56 of 56 four-tab switches on each build. In the seven-tab rotation, hits
fell from 56 to zero, with a 3.39 ms median penalty on these documents.
Video, canvas, more complex sites and high-resolution displays may behave
differently. Neither the list update nor the shell's content callback is a
physical display measurement. Window opening did not show a reliable win.

### Tab updates

I traced 20 switches with 150 tabs in a separate optimized window. Each
`Merlin.Shell.Snapshot` described two rows, the previous and current tab.
The 20 notification payloads ranged from 1,579 to 1,584 bytes. Startup,
structural changes, cross-window shared lists and revision recovery still
use full snapshots. In this workload one explicit blank page and 149
untouched Start tabs used two renderers and 230.5 MiB. This was an
instrumentation check under build load, without a paired timing run.

## Large libraries

With 5,000 completed downloads, the Library's first request used to return
all 5,000. It now returns 100 records and a lookahead row. The [downloads
probe](../../tests/e2e/probe_download_snapshots.py) timed 20 requests per
build after a warmup. These times include the local socket and Python JSON
decoding. They exclude the time to draw the panel.

| First downloads page | Before | After |
|---|---:|---:|
| Median round trip | 41.40 ms | **1.81 ms** |
| Mean browser CPU per request | 44.21 ms | 1.99 ms |
| Result as compact UTF-8 JSON | 1,455,564 bytes | 29,493 bytes |

Other operations showed no speedup in this run. The median recent-download
snapshot went from 0.16 to 0.28 ms and pause or resume plus a snapshot
from 0.60 to 0.71 ms (30 samples each). The [history
probe](../../scripts/probe_large_libraries.py) seeded 10,000 visits.
Reading 10,001 rows over 101 requests took 130.9 ms before and 153.7 ms
after. Median page times were 1.2 and 1.4 ms. This single comparison tests
the data service. It does not measure the shell's virtualized scrolling.

Library folders load on demand. Opening a native bookmark menu still
prepares its nested submenus up to two levels deep. Loading children
asynchronously while AppKit tracks the menu needs separate UI work.

## Loading CPU

A static page painted immediately, then waited on an image response.
CPU is summed across surviving processes, with 100% equal to one logical
core. Each row averages two intervals per build.

| Phase | Duration | Before | After |
|---|---:|---:|---:|
| Idle | 4 s | 0.96% | 0.98% |
| Progress moving | 4 s | 26.29% | 25.11% |
| Still loading, progress stationary | 5 s | **25.635%** | **0.845%** |
| After completion | 4 s | 3.33% | 3.05% |

The stationary phase began approximately 11 seconds after the image request.
The page was still loading in all four samples and finished after the server
released the response. The macOS process CPU energy counter averaged about
26.7 mW before and 0.5 mW after during this phase. This counter excludes
other device power usage. It cannot predict battery life.

## Content blocker

A standalone Rust benchmark requested cosmetic rules for two URLs without
network access. Averaging the medians of two runs per build, a simple
fixture fell from 416 to 242 µs per request. A URL with more site-specific
rules changed from 316 to 319 µs. The measurements ran under compiler
load. They provide no evidence of a universal speedup or a specific
reduction in browser launch time.

The optimized bundle includes an 8,358,042-byte precompiled default
blocker resource. Changed lists and resources still use validated rebuilds.
This cost is in the app bundle, separate from the measured footprint.

## Test coverage

Every one of 250 browser test cases passed at least once with the
optimizations, including the opt-in floating video and Finder checks.
The first parallel pass had failures in session loading, a menu startup,
keyboard handling and the 150-tab list. Two session tests were using HTTP
request counts on a cacheable fixture. They passed after switching to an
uncached page and waiting for the initial navigation. The other cases
passed in isolation. After URL preparation was added, 46 cases covering
tabs, the shell API, addresses, sessions, defaults and private browsing
passed again on that build.

The two Rust workspaces passed 280 core tests and 380 shell tests, as
well as formatting and strict Clippy. Eight focused GPUI tests passed
for Metal and drawable parking. The native test binaries passed 23
modal browser tests and 50 blocker tests. All 94 upstream patches
verified against the pinned source. The upstream thumbnail unit test
was syntax checked, without running the full Chromium unit suite.

The React suite passed 225 tests. The 51 Python tests and eight site
tests also passed. The separate `pnpm site:check` command stopped at
the pre-existing outdated `site/native/NOTICE.txt` in the untracked
website. These measurements do not cover a full display-scale and
multiple-monitor matrix, a long battery run or comparison with other
browsers.

## Final build cross-check

I repeated the full runtime probe on the baseline and final builds
consecutively later the same day. This is one additional pair. I kept
these results separate from the earlier two passes. Latencies below
are medians except for the single foreground restore.

| Workload | Before | Final |
|---|---:|---:|
| 20 empty tabs | 483.84 MiB | 201.68 MiB |
| 20 live sites after switching | 858.66 MiB | 780.25 MiB |
| 20 restored tabs at 14 s | 638.09 MiB | 267.79 MiB |
| Documents loaded at 14 s | 20 | 2 |
| Foreground restore paint | 797.68 ms | 805.16 ms |
| Create a Start tab | 7.53 ms | 6.07 ms |
| Direct first navigation from Start | 48.07 ms | 86.61 ms |
| Enter to first paint after a URL query | 50.92 ms | 68.92 ms |
| Open 20 sites directly with URLs, first paint | 61.56 ms | 45.62 ms |
| Switch through 20 sites to second animation callback | 21.69 ms | 27.54 ms |
| Chromium presentation, four tabs | 15.35 ms | 15.54 ms |
| Chromium presentation, seven tabs | 18.02 ms | 18.90 ms |
| Open window to appearance in the window list | 59.17 ms | 51.69 ms |
| Six windows, forced drawing | 541.08 MiB | 539.42 MiB |
| CPU during stalled loading, percent of one core | 25.52% | 0.96% |

The memory reductions repeated. Window opening, 20-site switching and
page-load timings varied between runs. All 56 presentation measurements
succeeded on each build. Seven-tab rotations again lost all saved-frame
hits. The clearest latency cost was the first navigation from an empty tab.

## How to repeat the comparison

Use two isolated assembled bundles and the same checkout of the test
harness for both. Run on a quiet machine with the same display and power
settings. Reverse the order on the second pass.

```sh
MERLIN_APP=/path/to/before/Merlin.app scripts/run_e2e_tests.sh --allow-other-build probe_runtime
MERLIN_APP=/path/to/after/Merlin.app scripts/run_e2e_tests.sh --allow-other-build probe_runtime
MERLIN_PROBE_SNAPSHOTS=30 MERLIN_APP=/path/to/after/Merlin.app scripts/run_e2e_tests.sh --allow-other-build probe_download_snapshots
```

The [runtime probe](../../tests/e2e/probe_runtime.py) uses a local 64-card
page under distinct loopback hostnames and the
[process meter](../../scripts/final_bench/probe.c). It records JSON for
each stage. The first pair used a development copy of the probe, the reverse
pair used the checked-in version. Workloads matched within each pair. The
page before the stalled image used localhost in the first pair and a
different loopback hostname in the second. Each trial used a fresh
temporary profile, mock keychain, isolated bundle identifier and separate
application preferences.

- Apple M2, 16 GiB, macOS 27.2.1, Chromium 159.0.8154.34.
- Baseline source at `5c4446e` with existing local edits. Optimized runtime
  through `2c33b03` and follow-up `a83b887` used the same local edits.
  Both GPUI executables were built
  with Cargo's release profile. The native frameworks were relinked using
  the local Chromium Release objects and flags, substituting rebuilt Merlin
  and affected upstream objects, including the Rust bridge. Existing app
  resources and build templates were reused. Assembly used `--allow-stale`
  because those templates belong to another build. These are development
  comparisons. A clean release rebuild remains necessary for qualification.
- The first pass encountered low disk space around restore, and a temporary
  compiler cache was removed. The second pass reproduced the reduction
  in loaded documents and footprint. Other activity on this Mac, especially
  under memory pressure, can affect small timing differences.
- The shell test API allows hidden windows to draw. Chromium's test flags
  suppress background throttling. External WebKit services may fall outside
  the sampled process tree. These data cover synthetic local pages on one
  machine. They do not establish comparative performance on the public web.
