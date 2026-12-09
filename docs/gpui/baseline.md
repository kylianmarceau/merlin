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
`scripts/assemble_react_app.py --shell gpui`) on the same engine build,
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
