# GPUI port: parity

One row per behaviour (plan, section 8). React sources are cited at
`rn-shell-final` once that tag exists; until the cutover they are the same
paths on `main`.

| Area | Behaviour | React source | GPUI source | Checked by | Status |
|---|---|---|---|---|---|
| Startup | `main.m`: framework load, argument handling, `ChromeMain` | `packages/shell/macos/main.m` | `merlin-abi/src/entry.rs` | e2e `test_keys`, startup trace | Done |
| Hosting | One interface view per Chromium window, input routed to GPUI | `MerlinRootView.mm` | `merlin-macos/src/root.rs`, `merlin-shell/src/host.rs` | e2e `test_keys`, `test_hints`, `test_tabs` | Done |
| Bridge | Snapshot, event, call and request types | `platform/protocol.ts` | `merlin-protocol/src/{types,events,calls}.rs` | `merlin-protocol/tests/protocol.rs` | Done |
| Bridge | Snapshot validation, stale session and revision rejection | `platform/protocol.ts` | `merlin-protocol/src/validate.rs`, `merlin-state/src/store.rs` | `protocol.rs`, `store.rs` tests | Done |
| Bridge | Request IDs, replies and 30 s timeouts | `platform/engine.ts` | `merlin-protocol/src/client.rs` | `protocol.rs` | Done |
| Bridge | Snapshots coalesced to one per window per turn | `state/store.ts` | `merlin-shell/src/gpui_app.rs` | review | Done |
| State | Unchanged tabs and downloads keep their objects | `state/store.ts` (`shareUnchanged`) | `merlin-state/src/store.rs` | `store.rs` tests | Done |
| State | Native menu panels; a sheet retires the command palette | `state/store.ts` | `merlin-state/src/store.rs` | `store.rs` tests | Done |
| State | Pinned tabs remember their home | `state/store.ts`, `state/pinned.ts` | `store.rs`, `pinned.rs` | `store.rs` tests | Done |
| State | Hover card and peek dismissal | `state/store.ts` | `store.rs` | `store.rs` tests | Done |
| State | Address suggestions: late replies, greyed rows, selection | `state/omnibox.ts` | `merlin-state/src/omnibox.rs` | `omnibox.rs` tests | Done |
| State | Surfaces: site questions over dialogs over the command menu over popovers | `state/surfaces.ts` | `merlin-state/src/surfaces.rs` | `surfaces.rs` tests | Done |
| State | Spaces: catalog, views, swipes, names | `state/spaces.ts` | `merlin-state/src/spaces.rs` | `spaces.rs` tests | Done |
| State | Favourite folders and the favourites grid | `state/favouriteFolders.ts`, `state/favouriteGrid.ts` | `favourite_folders.rs`, `favourite_grid.rs` | their tests | Done |
| State | Tab drag: drop zones, split partner, reorder, contact | `state/tabDrag.ts` | `merlin-state/src/tab_drag.rs` | `tab_drag.rs` tests | Done |
| State | Tab names and symbols over snapshots | `state/tabLooks.ts` | `merlin-state/src/tab_looks.rs` | `tab_looks.rs` tests | Done |
| State | Unread counts from titles | `state/unread.ts` | `merlin-state/src/unread.rs` | `unread.rs` tests | Done |
| State | Page engines per site; private site preferences | `lib/engines.ts`, `state/privateSitePrefs.ts` | `engines.rs`, `private_site_prefs.rs` | their tests | Done |
| Preferences | Same user-defaults keys and encodings; defaults never written | `state/shellPrefs.ts`, `state/shellPrefsStorage.ts` | `merlin-state/src/prefs.rs` | `prefs.rs` tests | Done |
| Theme | Every colour role, light and dark, ten workspace colours | `components/ui/tokens.ts` | `merlin-theme/src/palette.rs` | `merlin-theme/tests/theme.rs` against the React values | Done |
| Theme | Site colours, glass, New Tab falcon, pinned tiles | `components/ui/tokens.ts` | `merlin-theme/src/chrome.rs` | `theme.rs` against the React values | Done |
| Motion | Curves and springs as React Native computes them | `components/ui/motion.ts`, React Native `bezier.js`, `SpringAnimation.js` | `merlin-theme/src/motion.rs` | `theme.rs` against React Native's own code | Done |
| Theme | Appearance, Reduce Motion from Merlin or macOS | `components/ui/theme.tsx` | `merlin-theme/src/theme.rs` | `theme.rs` tests | Done |
| Platform | Shell preferences in user defaults (`MerlinShell.<key>`) | `MerlinShellModule.swift` | `merlin-macos/src/defaults.rs`, `merlin-shell/src/platform.rs` | `defaults.rs` test | Done |
| Platform | SF Symbols tinted with a role, cached by name, size, weight, colour and scale | `MerlinSymbolView.swift`, `ui/Icon.tsx` | `merlin-macos/src/symbols.rs`, `merlin-ui/src/icon.rs` | `symbols.rs`, `icon.rs` tests | Ported; gallery comparison pending |
| Platform | Native pop-up menus: ticks, symbols, submenus, destructive items | `ShellInteraction.swift` (`MenuChoice`) | `merlin-macos/src/menus.rs`, `merlin-ui/src/menu.rs` | `menus.rs` tests | Ported; e2e pending |
| Primitives | Press, hover and keyboard focus; a press dips the control on the press spring | `ui/interaction.ts`, `ui/Pressable.tsx`, `usePressScale` | `merlin-ui/src/press.rs`, `merlin-ui/src/motion.rs` | `motion.rs` tests | Ported; gallery comparison pending |
| Primitives | Button, IconButton, RoundButton: variants, sizes, selected fill, focus ring, disabled | `ui/Button.tsx` | `merlin-ui/src/button.rs` | `button.rs` tests | Ported; tooltips and frame reporting pending |
| Primitives | Divider, dashed rule, key cap | `ui/Divider.tsx`, `ui/KeyCap.tsx` | `merlin-ui/src/rule.rs` | `rule.rs` tests | Ported; gallery comparison pending |
| Primitives | Toggle, checkbox, segmented control with sliding thumb, pop-up button, slider, picture choice | `ui/Toggle.tsx`, `ui/Checkbox.tsx`, `ui/Segmented.tsx`, `ui/Choice.tsx`, `ui/slider.ts` | `merlin-ui/src/controls.rs` | `controls.rs` tests | Ported; VoiceOver slider steps pending |

## Deliberate differences

- **Letter spacing.** GPUI has no tracking; type styles keep their sizes,
  lines and weights, and `TypeStyle::tracking` records the React value
  until GPUI draws it.
- **Snapshot coalescing** happens before the store, once per run-loop turn
  per window, rather than in React's batched renders; the latest snapshot
  for each window always wins, as before.
