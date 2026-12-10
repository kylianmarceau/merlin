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
| Primitives | Button, IconButton, RoundButton: variants, sizes, selected fill, focus ring, disabled | `ui/Button.tsx` | `merlin-ui/src/button.rs` | `button.rs` tests | Ported; gallery comparison pending |
| Primitives | Divider, dashed rule, key cap | `ui/Divider.tsx`, `ui/KeyCap.tsx` | `merlin-ui/src/rule.rs` | `rule.rs` tests | Ported; gallery comparison pending |
| Primitives | Toggle, checkbox, segmented control with sliding thumb, pop-up button, slider, picture choice | `ui/Toggle.tsx`, `ui/Checkbox.tsx`, `ui/Segmented.tsx`, `ui/Choice.tsx`, `ui/slider.ts` | `merlin-ui/src/controls.rs` | `controls.rs` tests | Ported; VoiceOver slider steps pending |
| Primitives | Text field: macOS editing keys and Emacs Control keys, word and line motion, undo of runs of typing, marked text, paste on one line, double and triple click | `ui/Field.tsx` (AppKit's `NSTextField`) | `merlin-ui/src/editing.rs`, `merlin-ui/src/field.rs` | `editing.rs` tests | Ported; input-method layouts by hand pending |
| Primitives | Panels, glass plates, popover surfaces with arrows, layers | `ui/Panel.tsx`, `ui/Glass.tsx`, `ui/PopoverSurface.tsx`, `ui/layers.ts` | `merlin-ui/src/surface.rs` | review; gallery | Ported |
| Primitives | Popovers: placement, outside press, Escape, blur | `ui/Popover.tsx`, `OutsidePress` | `merlin-ui/src/popover.rs`, `merlin-ui/src/dismiss.rs` | `popover.rs` tests | Ported |
| Primitives | Tooltips on the hover gate, with shortcut keys | `ui/Tooltip.tsx`, `lib/hover.ts` | `merlin-ui/src/tooltip.rs`, `merlin-state/src/hover.rs` | `hover.rs` (every `hover.test.ts` case), `tooltip.rs` tests | Ported |
| Primitives | Menu, popover and list rows; row key actions | `ui/MenuRow.tsx`, `ui/ListRow.tsx`, `ui/rowActions.ts` | `merlin-ui/src/rows.rs` | `rows.rs` tests | Ported |
| Primitives | Dialogs, sheets, the centred pop-up, settings forms | `ui/Dialog.tsx`, `ui/Sheet.tsx`, `ui/CenteredPopup.tsx`, `ui/Form.tsx` | `merlin-ui/src/overlay.rs` | review; gallery | Ported |
| Primitives | Notices, badges, progress, spinner, equaliser, empty states, loading bar, shake | `ui/Feedback.tsx`, `ui/LoadingBar.tsx`, `ui/motion.ts` | `merlin-ui/src/feedback.rs`, `merlin-ui/src/motion.rs` | their tests | Ported |
| Primitives | Theme scopes | `ui/theme.tsx` (`ThemeScope`) | `merlin-ui/src/style.rs` | gallery | Ported |
| Platform | Window drag and the double-click action; sideways swipes; file drags out | `ShellWindow.swift`, `ShellSwipe.swift`, `FileDrag` | `merlin-ui/src/gesture.rs` (GPUI's own drag and scroll events) | `gesture.rs` tests | Ported |
| Platform | Root view appearance; Reduce Motion and dark mode followed | `ShellWindowAppearance.swift`, `theme.tsx` | `merlin-macos/src/{root,system}.rs`, `merlin-shell/src/look.rs` | `system.rs` test | Ported |
| Recovery | Error boundary, Reload Interface, Copy Diagnostics; bridge reload after failures outside drawing, three a minute | `InterfaceBoundary.tsx`, `AppDelegate.mm` | `merlin-shell/src/{recovery,browser_window}.rs`, `merlin-state/src/recovery.rs` | e2e `test_interface` | Done |
| Sidebar | Tab menu: pin, duplicate, mute, sleep, rename, look, move to a space, split, WebKit, close others and below | `state/actions.ts` (`tabMenu`) | `merlin-state/src/tab_menu.rs`, `merlin-shell/src/tab_menu.rs` | `tab_menu.rs` tests | Ported |
| Sidebar | Group menu: rename, colour, collapse, ungroup, close | `state/actions.ts` (`groupMenu`) | `tab_menu.rs` (`group_menu`, `group_choice`) | `tab_menu.rs` tests | Ported |
| Sidebar | Hover card on the hover gate: title, address, home of a pinned tab, actions | `tabs/HoverCard.tsx`, `lib/hover.ts` | `merlin-shell/src/hover_card.rs` | e2e `test_tab_strip` | Done |
| Sidebar | Naming dialog: rename a tab, group, folder or space; name a new group or space, with its own data or not | `tabs/GroupNameDialog.tsx`, `state/actions.ts` (`submitGroupDialog`) | `merlin-state/src/naming.rs`, `merlin-shell/src/naming.rs`, `merlin-ui/src/overlay.rs` (`popup_field`) | `naming.rs` tests; New Space opens it on the GPUI build | Ported |
| Sidebar | Resize edge: follows the pointer, snaps to the default, rubber-bands past the limits with a tick at each, springs back at the pointer's speed; double click resets | `tabs/Sidebar.tsx` (`ResizeEdge`), `ui/motion.ts` (`rubberBand`, `springBack`) | `merlin-state/src/sidebar_edge.rs`, `merlin-shell/src/resize_edge.rs` | `sidebar_edge.rs` test; dragged with the harness's `drag` on the GPUI build | Ported |
| Sidebar | Row drags: lift, rows make room, a rest on another row groups them, up over the favourites pins into the slot (the tile shows as it would be), out over the page splits on a drop zone or leaves for a window of its own; ticks at each step | `tabs/TabList.tsx`, `tabs/TabRow.tsx`, `tabs/FavouriteGrid.tsx` (`setFavouriteZone`, `pinDrop`) | `merlin-state/src/drags.rs`, `merlin-shell/src/row_drag.rs`, `merlin-shell/src/sidebar.rs` | `drags.rs` tests; reorder, group, pin and split dragged with the harness's `drag` on the GPUI build | Ported |
| Page | Drop zones and the drag card: zones slide in from each pane's edges, grow, lean towards and light under the tab; the card says split or window | `tabs/TabDropOverlay.tsx` | `merlin-shell/src/drop_overlay.rs` | split by drag on the GPUI build | Ported |
| Sidebar | Favourite tile drags: the tile lifts and follows, the others spring to the places they would take; resting on another tile's middle rings it and letting go there makes a folder; a moved tile holds its slot until the order catches up | `tabs/FavouriteGrid.tsx` (`Cell`, `MergeRing`, `IncomingTile`) | `merlin-state/src/favourite_grid.rs` (`GridShape`), `merlin-state/src/favourite_folders.rs` (`flat_index`), `merlin-shell/src/tile_drag.rs`, `merlin-shell/src/favourites.rs` | `favourite_grid.rs`, `favourite_folders.rs` tests; moved and folded with the harness's `drag` on the GPUI build | Ported; a newly pinned tile doesn't pop in yet |
| Sidebar | Folder pop-over: a folder opens under its tile with its name and tiles, which work as in the grid; choosing a tab, ungrouping or its going down to one tab closes it | `tabs/FolderPopover.tsx` | `merlin-shell/src/favourites.rs` (`folder_popover`), `merlin-shell/src/tab_menu.rs` | opened and chosen from on the GPUI build | Ported |
| Sidebar | A tile pinned since the grid first showed (the first one too) pops in from a little smaller on the pop spring; tiles there from the start don't | `tabs/FavouriteGrid.tsx` (`fresh`), `ui/motion.ts` (`useArrival`) | `merlin-shell/src/favourites.rs` (`cell`), `merlin-ui/src/motion.rs` (`use_arrival`) | a pin filmed on the GPUI build | Ported |
| Sidebar | Bookmarks under the favourites: the Bookmarks Bar's bookmarks then Other Bookmarks as a folder, at most six with "N more" for the Library; the heading folds it; a bookmark opens here (⌘: a new tab), a folder as a menu two levels deep; the context menu opens, copies or deletes; read again when a star changes or the pointer comes to it | `bookmarks/SidebarBookmarks.tsx`, `bookmarks/BookmarksBar.tsx` (`useBarBookmarks`), `state/actions.ts` (`bookmarksBar`, `openBookmark`, `bookmarkFolderMenu`, `bookmarkMenu`, `loadPageFavicon`), `favicon/Favicon.tsx` (`PageFavicon`) | `merlin-shell/src/sidebar_bookmarks.rs`, `merlin-state/src/bookmarks.rs`, `merlin-ui/src/favicon.rs` (`PageIcon`) | `bookmarks` tests in merlin-state; on the GPUI build a bookmark made by `tabs.bookmark`, folded and unfolded, re-read on the pointer and opened from its row | Ported. A bookmark for a site Settings sends to WebKit opens in Chromium until WebKit tabs (3.8) |
| Window | Hidden tabs peeking in: a thin strip at the edge (thinner at the screen's edge) brings the sidebar, or the strip on top, in over the page in a floating card on the sidebar's spring; it slides away a moment after the pointer leaves it and its slack, unless the address is being typed; Keep Sidebar Open keeps it | `window/BrowserWindow.tsx` (`SidebarPeek`, `StripPeek`, `FloatingShell`), `state/actions.ts` (`peek`, `unpeek`) | `merlin-shell/src/browser_window.rs` (`tabs_peek`, `sidebar_column`), `merlin-shell/src/actions.rs`, `merlin-shell/src/strip.rs` (floating) | the harness's `move` to the edge and away on the GPUI build | Ported. The slack beside the card takes the pointer, so a click there doesn't reach the page; a native menu open over the peek doesn't hold it yet; the floating sidebar shows the address without taking typing, which stays in the toolbar |
| Window | Link peek: the page `gf` or `:peek` opens, in a card over the dimmed window with its title, host or a spinner, Open in Tab and Close; a press on the dimmed page closes it; Escape and ⌘↩ are Chromium's, in the page | `page/PeekOverlay.tsx` | `merlin-shell/src/browser_window.rs` (`peek_overlay`, `sync_peek`) | `test_peek` on the GPUI build; the harness's presses on the close button, the dimmed page and Open in Tab | Ported. The card fades and rises on the dialog's presence rather than React's scale; the globe stands in for the page's icon, as in React |
| Window | The shell's colour: the base tint (or a site's own shell colour) and, under it, the space's gradient of one to three colours at its angle with its texture's lines; while the window isn't in front an opaque lighter cover, and the tabs fade to 62% | `window/BrowserWindow.tsx` (`ShellTint`, the inactive cover, `tabsFade`), `ui/WorkspaceTint.tsx`, `packages/shell/macos/ShellGradient.swift` (`workspace`) | `merlin-shell/src/shell_tint.rs`, `merlin-state/src/workspace_theme.rs` (`stretched_ramp`, `stripes`, `space_theme`) | `workspace_theme` tests check the ramp against GPUI's shader at points across tall, wide and square areas; a three-colour tweed theme on the GPUI build | Ported. GPUI's gradients take two stops, so three colours are two layers, the second rising from clear; the same ramp as Core Animation's unit-square gradient |
| Window | Pop-up windows a page opens: a title bar with the connection's badge (site information), the host and Loading…, over the page, and nothing that could pass for a browser window; a fullscreen video shows alone | `window/PopupWindow.tsx` | `merlin-shell/src/browser_window.rs` (`popup_window`) | `test_signin`'s sign-in pop-up on the GPUI build | Ported. The site information pop-over the badge anchors arrives with the toolbar's (3.3) |
| Sidebar | A private window says so under the address, with the eye crossed out | `tabs/Sidebar.tsx` | `merlin-shell/src/browser_window.rs` (`sidebar_column`) | a private window's film on the GPUI build | Ported |
| Tab strip | Layout: pinned dock, groups and their chips, splits, widths held while closing, scrolling lane | `tabs/stripLayout.ts` | `merlin-state/src/strip_layout.rs` | `strip_layout.rs` (every `stripLayout.test.ts` case) | Done |
| Tab strip | The strip: joined active tab, washes, close and sound buttons, New tab, downloads, drag regions; tabs slide as they reflow | `tabs/TabStrip.tsx` | `merlin-shell/src/strip.rs` | e2e `test_tab_strip` 3/3 | Ported |
| Tab strip | Strip tab drags: a tab or a split follows the pointer while the others close up, a tick at each place, and holds its place until the order catches up; pulled down onto the page it splits on a drop zone or leaves for a window of its own, faded where it was | `tabs/TabStrip.tsx` (`Drag`, `useTabPan`) | `merlin-state/src/strip_layout.rs` (`StripDrag`, `drag_slots`), `merlin-shell/src/strip_drag.rs` | `strip_layout.rs` tests; reordered and split with the harness's `drag` on the GPUI build | Ported |
| Spaces | The space manager: which space shows, new tabs join it, strays, switching, `:space` commands, saved spaces | `state/spaceManager.ts` | `merlin-state/src/space_manager.rs`, `merlin-shell/src/model.rs` | `space_manager.rs` tests; e2e `test_workspaces`, `test_space_data` | Ported |
| Spaces | Space menus: the switch menu, a space's own menu (data note, rename, icon, colour, save, order, New Space, reopen, close), Delete Space asked first, with its data when no other space uses it | `state/actions.ts` (`spaceSwitchMenu`, `spaceMenu`), `state/spaceManager.ts` (`removeSpace`) | `merlin-state/src/space_menu.rs`, `space_manager.rs` (`delete`, `update`, `move_space`), `merlin-shell/src/spaces.rs` | `space_menu.rs` and `space_manager.rs` tests | Ported; WebKit's copy of a deleted space's data waits for WebKit pages (3.8) |
| Spaces | Switcher with dots when crowded, New Space, ⋯ (More), the heading over a space's tabs, the strip's chip | `tabs/Spaces.tsx`, `tabs/WindowButtons.tsx` (`SidebarFooter`, `MoreButton`) | `merlin-shell/src/{spaces,footer}.rs` | on the GPUI build: a switcher press shows the space and New Space opens the naming dialog | Ported; More lacks the update entry until updates are ported |
| Spaces | The slide: two fingers move the space, past a quarter (or a flick) the next slides in, past the last a new one; a space chosen otherwise slides in from its side; the hint at the edge | `tabs/Spaces.tsx` (`useSpaceSlide`, `SpaceHint`) | `merlin-state/src/spaces.rs` (`slide_hint`, `swipe_end`), `merlin-shell/src/slide.rs` | `spaces.rs` tests | Ported; the swipe not yet driven on screen (the harness posts no trackpad phases) |
| Tests | Pointer commands find, probe, hover, move, press and drag (and hold) GPUI's controls through its accessibility tree | `tests/e2e/background_app.m` (React views) | the same file's GPUI branches | e2e `test_tab_strip` | Done |
| Rules | House rules: tokens only, layers downwards, unsafe only in platform crates | `conventions.test.ts` | `merlin-ui/tests/conventions.rs` | itself | Done |

## Deliberate differences

- **Letter spacing.** GPUI has no tracking; type styles keep their sizes,
  lines and weights, and `TypeStyle::tracking` records the React value
  until GPUI draws it.
- **Snapshot coalescing** happens before the store, once per run-loop turn
  per window, rather than in React's batched renders; the latest snapshot
  for each window always wins, as before.
- **Pop-over scale** is about the centre: GPUI has no transform origin, so
  a pop-over grows from its middle rather than from its arrow.
- **Row actions** are keys only: AccessKit has no custom actions, so
  VoiceOver's actions menu on rows is missing until it does.
- **Spinner** is the progress ring turning, rather than AppKit's
  `NSProgressIndicator`.
- **Gradients** with more than two stops and radial ones (the loading bar's
  glow, the area light) are drawn as quad grids and concentric ellipses.
- **Recovery after a panic during layout or paint** isn't possible: GPUI's
  frame has no unwinding point, so only the window's render and the shell's
  own entry points recover. A panic there ends the browser, as one in
  Chromium would.
- **Hidden windows** stop drawing until they are on screen; a test instance
  (`--merlin-test-shell-api`) keeps drawing them, as React did.
- **Tests read GPUI through accessibility.** React's views were native
  views the harness walked; GPUI draws one view, so the harness finds,
  probes and reads controls through AccessKit's tree, and sends pointer
  events to the view as its tracking area would. Words a test reads
  (tooltips, hover cards) are labelled static text, which VoiceOver reads
  too; other plain text stays out of the tree until it has an element id.
