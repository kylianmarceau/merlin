# Merlin efficiency trials

## Desktop memory, 22 December 2026

An intermediate build used less memory in seven of eight local Chromium
workloads. The largest differences were 51 MiB in animation, 41 MiB in
blur and 34 MiB in canvas. The blinking cursor workload used 7 MiB more.
This was one comparison on battery power. It is too early to treat these
differences as typical or to draw conclusions about JavaScript speed.

| Chromium `memory.desktop` story | v0.6.11, MiB | `5f37f17`, MiB | Change |
|---|---:|---:|---:|
| Animation | 329.66 | 278.83 | −15.4% |
| Blinking cursor | 216.22 | 223.15 | +3.2% |
| Blur animation | 402.07 | 361.19 | −10.2% |
| Canvas | 231.10 | 196.83 | −14.8% |
| GIF | 303.48 | 293.66 | −3.2% |
| Scrolling | 283.96 | 268.13 | −5.6% |
| WebGL | 267.15 | 239.01 | −10.5% |
| 1,000 sequential web workers | 273.82 | 241.70 | −11.7% |

Both apps ran on the same 16 GiB Apple M2 Mac with macOS 27.2.1 and
Chromium 159.0.8154.34. The baseline was `f11e436`. The table shows
the OS-reported private footprint of all processes after Telemetry
requested garbage collection. Each row is a separate workload. The
figures cannot be added or used to estimate total system memory.

The candidate ran first. Each story used a disposable profile and a
background test window with page rendering enabled. Both builds first
opened a neutral document to attach the native page view. The old build
could otherwise start a 100 × 100 drawing buffer even when the window was
much larger. Every included page was visible to Chromium at 1080 × 844
CSS pixels and 2× scale. The probe checked the graphics buffers, page
activity, GIF decoding and worker completion.

The first baseline attempt timed out while preparing the window. The
next completed run had one 1000 × 744 WebGL result. The table uses a
fresh baseline WebGL run at the matching dimensions. No decision to
retry depended on a memory value.

## Separate experiments

These comparisons isolate individual changes. Some features were
enabled only for their own experiments. The process-tree measurements
here include the browser, GPU, renderer and utility processes during
ordinary operation without Telemetry's forced collection.

* **Keyboard.** Four alternating pairs on `f728c4e` with three Metal
  drawables compared the display clock with drawing keyboard changes
  at the next Core Animation commit. Median time to highlight a Control-T
  selection went from 25.75 to 13.70 ms with 164 tabs and from 19.50 to
  7.95 ms with four tabs. Time from pressing `:` to the command field
  accepting input went from 29.36 to 24.36 ms. These are medians of
  per-run medians from AppKit input and accessibility probes. They
  measure the selected control, not physical display latency. The probe
  waited for Start to release its input client before timing each run.
* **Tab updates.** On the same Chromium engine, directly decoding the
  changed rows reduced time in the shell notification from 5.46 to
  2.86 ms for a 320-tab opening burst and from 4.14 to 2.29 ms for
  closing. The complete sequence of requests took 229 to 238 ms on
  opening and 173 to 179 ms on closing, a slowdown. These four pairs
  compared `5f37f17` with `f728c4e` before adjacent edits were batched.
* **Image reuse.** In six alternating pairs, retrieving and returning a
  shared image on Chromium's client thread took 219 ns before and 21 ns
  after removing ID formatting and redundant reference counts. With an
  expiry timer, the measurements were 218 and 31 ns. The test reuses
  a fake backing and measures CPU work only. It excludes drawing and
  allocation of new GPU textures.
* **Fonts.** In two alternating pairs on `d3ae1ec`, using read-only
  Core Text font tables reduced idle footprint from 466 to 418 MiB
  across ten font-heavy documents and from 548 to 519 MiB across sixteen
  text documents. Both the layout and rendered image digests matched.
* **Idle canvases.** In four pairs with four 1280 × 720 surfaces and
  eleven seconds without drawing, allowing unused images to expire
  reduced footprint from 252 to 209 MiB for 2D and from 262 to 220 MiB
  for WebGPU. The 95th percentile of active frame intervals changed by
  at most 0.1 ms in both tests.
* **Hidden WebGL.** In four pairs with eight tabs, releasing discardable
  buffers after two seconds in the background reduced footprint at
  fourteen seconds from 587 to 396 MiB. Median time to the next animation
  frame on return increased from 17.47 to 18.43 ms. The 95th percentile
  increased from 33.43 to 33.77 ms. The tests also checked pixels and
  drawing state across switches.
* **Favicons.** Four alternating pairs used the same Chromium framework
  with two shells, `d3ae1ec` and `5f37f17`. Scrolling past 96 different
  icons used 2.5% fewer CPU instructions and 1% less CPU time. The first
  sweep took 4.5% more CPU time. The difference in settled footprint was
  less than 1 MiB.

## Repeat the comparison

Use the [benchmark setup instructions](../../tests/e2e/README.md) to
prepare the two apps, Chromium tools and GIF fixture. Keep the display,
power source and test inputs unchanged throughout. The following command
also runs the local Speedometer, JetStream and MotionMark suites.

```bash
MERLIN_TELEMETRY_ATTACH=1 MERLIN_TELEMETRY_MEDIA=gif \
  python3 tests/e2e/compare_standard.py \
  /path/to/baseline/Merlin.app /path/to/candidate/Merlin.app \
  target/browser-comparison --rounds 4
```

The driver alternates which build runs first and retains the individual
logs and paired measurements. Use `--only tm` for the desktop memory
stories or `--only web` for BrowserBench.
