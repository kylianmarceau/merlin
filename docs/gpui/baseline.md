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

None yet.
