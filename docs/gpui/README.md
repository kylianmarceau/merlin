# The GPUI shell

Merlin's interface was ported from React Native to Rust, drawn by
[GPUI](https://gpui.rs/), on the `gpui-shell` branch, and replaced the React
Native shell in 0.6 (the last of that code is at the `rn-shell-final` tag).
The browser engine, its overlay and its patches didn't change beyond names:
the Rust executable took the React Native host's place behind the same C
ABI (`MerlinShellGetAPI`, `MerlinEngineGetAPI`, ABI 1). The React sources
these documents name are at that tag. How the shell works now is in
[shell/README.md](../../shell/README.md).

| Document | What it holds |
|---|---|
| [Efficiency trials](efficiency-trials.md) | Desktop memory by workload, isolated feature comparisons and how to repeat the tests |
| [baseline.md](baseline.md) | The 0.5.36 numbers each gate is compared with, and every gate's runs |
| [Runtime measurements](runtime-measurements.md) | Memory, tab and window latency, large libraries and CPU before and after the December optimizations |
| [PARITY.md](PARITY.md) | Every ported behaviour, with its React and Rust sources, and deliberate differences |
| [STATUS.md](STATUS.md) | Which phases and gates are done, and what is left |

## Layout

The shell is its own Cargo workspace in `shell/`:

| Crate | Job |
|---|---|
| `merlin-shell` | The `Merlin` executable: startup (the port of `main.m`), `MerlinShellGetAPI`, GPUI boot, recovery, startup trace |
| `merlin-abi` | Bindings to the two ABI headers, string ownership, `catch_unwind` at every entry |
| `merlin-protocol` | Snapshot, event, call and request types; the generated vocabulary; validation |
| `merlin-state` | The store per window, actions, overlay rules, spaces, preferences (no GPUI) |
| `merlin-theme` | Tokens, motion and springs, appearance, workspace tints, glass |
| `merlin-ui` | GPUI components: primitives, then features |
| `merlin-macos` | AppKit through `objc2`: root view, native views, glass, menus, SF Symbols, user defaults |
| `third_party/gpui` | Vendored GPUI (Ardia's fork; [UPSTREAM.md](../UPSTREAM.md)) |

Only `merlin-abi` and `merlin-macos` contain `unsafe` code.

## The Swift that stays

Some native code already worked and wasn't React, so it stays Swift for
now, built into one static library (`MerlinNative`, from `shell/native`
by `merlin-macos/build.rs`) and reached through `@_cdecl` C functions.
Its views are hosted as native views in the GPUI window:

- WebKit pages and picture in picture (`WebKitBridge.swift`);
- the update installer (`UpdateBridge.swift`);
- the Dock tile plug-in, a separate bundle macOS loads.

Porting them to Rust with `objc2` is optional, one at a time, each with
its e2e modules passing.

## Building

```sh
scripts/build_gpui_shell.sh        # shell/target/release/MerlinShell.app
python3 scripts/assemble_app.py \
  --engine-app ~/chromium/src/out/Release/Merlin.app \
  --shell-app shell/target/release/MerlinShell.app \
  --output shell/target/assembled/Merlin.app
(cd shell && cargo test --workspace)
```

The shell pins its toolchain (`shell/rust-toolchain.toml`). GPUI compiles
Metal shaders, so a fresh Mac needs the Metal toolchain once:

```sh
xcodebuild -downloadComponent MetalToolchain
```
