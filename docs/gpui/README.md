# The GPUI shell

Merlin's interface is being ported from React Native to Rust, drawn by
[GPUI](https://gpui.rs/), on the `gpui-shell` branch. The browser engine,
its overlay and its patches don't change: the Rust executable takes the
React Native host's place behind the same C ABI (`MerlinShellGetAPI`,
`MerlinEngineGetAPI`, ABI 1).

| Document | What it holds |
|---|---|
| [baseline.md](baseline.md) | The 0.5.36 numbers each gate is compared with, and every gate's runs |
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

## Building

```sh
cd shell
cargo build --release -p merlin-shell
cargo test --workspace
```

The shell pins its toolchain (`shell/rust-toolchain.toml`). GPUI compiles
Metal shaders, so a fresh Mac needs the Metal toolchain once:

```sh
xcodebuild -downloadComponent MetalToolchain
```
