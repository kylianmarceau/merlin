# Merlin shell design

How Merlin's shell looks and moves, and the rules that keep it consistent.
`tests/conventions.rs` enforces the rules marked **(tested)**. Token,
helper and component names are the React shell's, as the Rust ports'
comments cite them: `merlin-theme` holds the tokens (`tokens.rs`,
`palette.rs`, `chrome.rs`, `motion.rs`) and `merlin-ui` the components.

## Look: Tide

One tinted shell, a white page card on it, glass popovers. Every Space wears
a colour, one of the nine Ardia offers and in its order (`space_colour.rs`:
Neutral, Pink, Red, Orange, Yellow, Green, Blue, Purple and Plum) or a mix of
its own, chosen in Settings > Appearance or the Space's menu. It tints the
whole window over macOS vibrancy (`shellTint`). Dark ink is used for text and
primary buttons; the accent is only for focus, selection, switches and
progress. No icon chips or letter tiles in menus: rows lead with words, and
icons appear only where they say something (a file type, a device, a site).

Choosing a Space's colour also picks the accent beside it, which every
window shares. The stored accent names predate Tide and stay as the browser
saves them (`fern` goes with Green, `ocean` with Blue, `iris` with Orange).

## Window

- **Shell**: vibrancy under `shellTint` fills the window whenever tabs show;
  its empty space drags the window.
- **Sidebar** starts at 190 pt and resizes from 180 to 400 pt by dragging
  its right edge. Double-click the edge to reset. In regular windows the
  header places the current Space beside the traffic lights. Click the
  title or its chevron to create or switch Spaces, or right-click to
  edit. Long names truncate and the chevron stays visible. The address
  field retains its position below the header when shown here.
  Pinned tiles are 45 pt high. Glass groups them in a native container
  and changes each tile's tint on hover, press and selection. Classic
  keeps the outlined tiles. Inside an open folder, the panel supplies
  the material. The
  adaptive grid fits up to four tiles across and centres a short last
  row. Five tiles sit in rows of three and two. A dashed line separates
  the grid from the list. The chosen tile shows the site's colour in
  its fill and ring. A tile drags to a new slot. It
  lifts with a shadow, without scaling, and follows the pointer while the
  others spring aside, then settles into its slot on the `snappy` spring. A
  row dragged up over the tiles (or, with none yet, past the top of the
  list) is pinned where it is let go: the tiles make room for an outlined
  tile with its icon, and the row fades meanwhile. A trackpad tick marks
  each new slot (`tick`). A tile resting on the middle of another for a
  moment rings it in the accent (the tiles hold their places, the lifted
  one turns solid); let go there and the two make a folder, as Ardia's Top
  Apps do (`FolderTile`): their icons two by two in one tile, renamed or
  ungrouped from its menu; a tile leaves from its own menu. Pointed at, those
  icons draw a little apart. A press grows the folder's panel out of the tile
  (`FolderPopover`) while each icon travels to its own tile in it, and the
  ones there was no room for pop in last; another press, or a place chosen,
  sends all of it back (`fan.rs`). Folders are kept with the shell's
  preferences by their pinned home pages (`favouriteFolders`). A tile
  whose page title carries an unread count ("(3) …", "Inbox (12)", "5
  unread") shows it as a red badge in the tile's upper-right corner (`unreadIn`),
  a dot when the title only marks it; a folder adds its tiles' counts. As a
  count changes its digits roll, and the badge bounces when it grows.
  The optional Bookmarks section follows the tiles. Next come
  the open tabs with New Tab after the last and ⌘T at the trailing edge.
  Rows are 36 pt tall with 4 pt gaps. The selected tab has a translucent
  fill, a fine rim and a glow that follows the window colour and the
  tab shadow setting. Pressing a row selects it immediately.
  With nothing above the tabs, the
  hairline fades in only once the list scrolls; a "Current tab" pill points to the active
  row when it is out of sight; double-clicking the empty space under the
  rows opens a tab; once the rows overflow, New Tab stays put under the
  list. Rows fade their titles (`Fade`, no ellipsis), show three bouncing
  bars while the tab plays (`Equaliser`; a press mutes it), a Safari badge
  on WebKit tabs, a small chip at the icon's lower corner when the tab is
  muted or its media is paused, as Dia marks them (a crossed speaker or a
  pause sign, in the opposite of the shell's tone; a muted tab's unmute
  button then waits for the pointer), and, asleep, their
  icon dimmed and without its colour. Rows joining or leaving the list, and groups
  folding, animate as in Dia (`animateListChange`). A dragged row lifts
  into a white card with a shadow (no scale) and follows the pointer, while
  the rows it passes slide aside on the `snappy` spring with a trackpad tick
  at each place, as in Ardia (`rowShift`); let go, it springs into the gap
  and holds there until Chromium's order catches up. Resting the dragged
  row on the middle of another for a moment (`contactRow`, 450 ms) stops
  the rows making room and rings that row in the accent, the lifted card
  turning solid; let go there and the two make a tab group, or it joins
  that row's group, as in Ardia. Media playing, or paused, in a tab you
  have left gets a small player at the bottom, as in Dia (`MediaPlayer`):
  the track and its artist (else the tab's title and site), play or pause
  and skip as the page's own controls would (`tabs.media`, from Chromium's
  media session), the whole card going to the tab; a playing tab comes
  before a paused one, then the most recent. Play and pause are one shape
  whose halves pull apart, an arrow that skips leaves the way it points as
  its twin comes in behind it (`play.rs`), and the next track's title rolls
  into the last one's place. Where a page says how far along it is, a 3 pt
  line lies 4 pt above the player's foot (`scrub.rs`). Near the pointer it is
  6 pt with a knob, and the second line gives the time, which keeps count
  while it is dragged; the sound follows once it is let go. Arrow keys go ten
  seconds. A live stream, or a page that doesn't say, has no line. Its × (on
  hover) puts it away
  until that tab plays again. An engine that describes no media gets the
  sounding tab with its mute button. Downloads, an arrow in a circle, and
  More sit at the right of the header beside the Space's title, ending
  where the tiles below them do. While files arrive the circle becomes
  their progress ring, with a count for more than one. More opens the
  command menu, Library, Settings and saved Spaces. There is no bottom row
  unless something needs it: Extensions when absent from the toolbar, with
  More beside it, or a button the header has no room for
  (`header_controls`: the title keeps `SPACE_TITLE_MIN`, and More goes down
  before Downloads). Private windows keep the command menu, Library and
  Settings there. Navigation stays in the page toolbar.
- **Tabs on top** (`tabs = "top"`): the "Joined" strip, 48 pt after 84 pt
  for the traffic lights, drawn over the card so the active tab can overlap
  its edge. Tabs sit on the bottom of the strip. The active one is a 38 pt
  shape with 10 pt top corners in the toolbar's colour, joined to the
  toolbar by a concave 10 pt ear at each bottom corner (rings clipped to a
  square, so nothing paints over the translucent shell); it slides to a
  newly active tab on the `slide` spring (response 0.34 s, damping 0.9),
  which carries its speed into a new slide that interrupts it, and its colour cross-fades
  over 380 ms. Inactive tabs have no fill: a favicon, the title at body size
  fading out at its end (`Fade`, no ellipsis), a soft inset pill on hover
  and, as in Dia, no dividers between tabs; the close button shows on hover
  and on the active tab. Tabs share the width up to 148 pt; crowded, as in
  Dia, the active tab keeps at least 128 pt while the others shrink to
  64 pt, those under 96 pt drop their close button (and a split its
  titles), and past that the tabs scroll sideways behind a faded edge
  (`ScrolledLane`), bringing the active tab into view. After a close under
  the pointer the tabs keep their widths, so the next close button comes
  under it, until the pointer leaves the strip. With Glass, the
  pins share one plate, and a pin gets its own on it once it is hovered,
  pressed or active.
  Only the selected pin gets a 2 pt ring and the sidebar pin's
  tint and glow. The inset highlight leaves the full 34 pt cell clickable.
  While tabs slide after a close, a tab's close button fades and
  moves with it, and the hover card follows the tab that ends up under the
  pointer. A background tab that is loading breathes its icon
  (`useBreathe`); the active tab's loading is the bar under the address.
  A split view's two tabs are one piece, as in Ardia (`StripSplit`): the
  split symbol, each side's icon and title with a hairline between them,
  two cells wide, on a soft `splitChip` pill; when either side is active the
  joined shape runs under both and the focused side's title is the
  stronger. The sidebar puts a split's rows on the same pill.
  Dragging a tab, or a split as a whole, reorders it within its group a
  cell at a time and never into a split, the joined shape following it
  (`merlin-state`'s `strip_layout.rs`); pulled down past the strip it leaves the tabs, fading
  while the others close up (see Tab drops).
  At the right end the Space's icon and Downloads share one small pill of
  clear glass (`end_pill`), icons alone. Downloads sits last so its panel
  hangs at the window's right edge. The pill widens to the left when there is
  something to say, and folds back to its icons (`corner.rs`, `aside.rs`): a
  file on its way, for 2.3 s; one that has arrived, with Open, for 3.4 s; a
  page that sees or hears you, with Turn off, after which a small green sign
  stays until it ends. The newest takes the place of the last, and pointing at
  it keeps it. It never leaves the tabs less than 220 pt: with no more room
  than that it says nothing. With tabs in the sidebar there is no such pill.
  A tab that plays sound shows a speaker that mutes it;
  WebKit tabs carry a Safari badge on their icon.
  The card gets one 46 pt toolbar (32 pt when compact), as calm as Dia's:
  hide tabs, back, forward, reload, and the address, which runs to the
  toolbar's right end with the page controls' button in it. Holding Back
  or Forward (or right-clicking it) lists the pages that way.
- **A link opened behind the page** (Command-click, a middle click) lands in
  the tabs, in either layout (`lands.rs`). The tab is there at once; only what
  you see travels. A 26 pt chip with the site's icon and the link's words
  lifts off where the pointer was pressed and flies to the tab, sideways first
  and then up, folding its words away. Meanwhile the tab opens, and its icon
  and title show as the chip arrives. Several fly each to their own, six at
  most; to a tab out of sight it flies to the edge it is past. Opened with the
  keyboard or in front, and with Reduce Motion, a link simply opens.
- **Site colour** (Settings > Appearance), in either layout as in Ardia:
  with tabs on top the joined tab and toolbar take the site's colour; in
  the sidebar layout the toolbar does whenever the card has one (tabs
  hidden, or the address in the toolbar). The colour comes from the engine
  (`Tab.color`: the page's theme-color, else its icon's main colour). *Soft* (default) mixes it with
  86% white and draws ink from the same hue; *Vivid* darkens it until white
  text reaches 4.5:1; *White* ignores it. Crashed pages are always white and
  a new tab takes the Space's colour. "Tint the window with the site colour" replaces the
  workspace tint of the shell too. `siteChrome()` (`merlin-theme`'s `chrome.rs`) turns the
  colour into roles that `PaletteScope` patches over the toolbar and the
  active tab, so components still only name roles.
- **New tab page** keeps the search field just above the center of the
  viewport, in one of four designs: Echo, Keycap, Merlin 98 or Signal.
- **The new tab page wears the Space's colours**. Each design is drawn once,
  in its own colours, and `SpaceTint` turns them to the Space's first hue:
  field, Go button, chosen result and caret, and the previews in Settings. A
  colour keeps its own brightness, so text reads as well in every Space;
  only a light accent on a dark page may dim, for a hue that would wash out
  to white. Echo's page is the window's own blend run on under
  a veil (`new_tab::veil`), and the toolbar above it is the same picture.
  Neutral gives greys, and so does a private window whatever Space it came
  from. **(tested)**
- **The tulip** has the whole blend, a colour or a shade of it to each of its
  three petals (`new_tab::tulip::petals`). As a tab opens it comes up out of
  the field and opens, each petal on a spring of its own (`Bloom`); it leans
  to the pointer, and closes and sinks while an address is typed. Echo's is
  painted, on the processor and only when it has moved (`painted_tulip`). The
  key's, the pixel one and the dots follow the same `Bloom`. Signal's dots
  notice you as well (`lean.rs`): those within 64 pt of the pointer lean
  towards it, 4.5 pt at most, and brighten; a press sends a ring out that
  pushes them aside as it passes. Nothing moves until the pointer does.
- **Echo's field** is the address panel on the page (`start_page/echo.rs`,
  its sizes in `tokens/new_tab.rs`'s `echo`): the same 24 pt corners, and one
  sheet of glass that is a 58 pt field at rest and grows down round its list.
  The rows are the address panel's, a little taller (38), with icons under
  the field's icon and titles under what is typed. The rest of the address is
  filled in there too. **(tested)** At rest a prompt stands where the icon
  will be. It has no Return button, and no line between field and list. The
  other three designs keep lists of their own.
- **What Echo's glass sees.** Native glass blurs only the native views under
  it, and the page and the tulip are painted above those. So a small native
  picture of both lies under the field (`page_under_glass`,
  `Canvas::behind_glass`), hidden by the page everywhere but behind the glass,
  and the tulip's colours glow through the field's top edge. In Classic, and
  wherever glass is off, the field is painted.
- **The light round the field** (`FieldLight`) sets out from the top as a
  tab opens, runs round both ways and meets at the bottom. After Return it
  keeps going round until the page arrives. Reduce Motion, Quiet New Tab and
  Low Power Mode leave it, the petals and the rise out.
- **Space colours** are mixed on the panel the palette button opens, at the
  lower right of a new tab page, or from the Space's menu. A wheel of 640
  dots takes one to three colours; twelve blends named for birds are shown as
  the tulip each would give; the nine single colours are below them. Strength
  is a feather, texture is sand, and the dial says which way the colours run,
  its notch on the first colour's side. Every change goes on at once: a colour
  that is picked runs out over the window from where it was pressed (see
  Motion), and one that is dragged keeps up with the hand. Undo
  (Command-Z in the panel) takes back up to 60, one stroke of a slider or
  the wheel counting as one. It opens by itself once, on the first new tab.
- **A blend** (`merlin-theme`'s `blend.rs`) gives each colour its own side of
  the window. Strength changes how rich the colours are and never how light
  they are past the point where text reads at 4.5:1. **(tested)**
- **Open in this window**, under the new tab page's card: each of the
  window's other pages on a soft pill of its own (hover and pressed fills),
  4 pt apart, a long title shrinking to an ellipsis inside it.
- **New tabs as a pop-up** (Settings > Appearance, kept by the shell in
  AppKit's defaults rather than the profile): New Tab and Command-T open a
  search pop-up over the current page under a light veil; the sidebar's New
  Tab row reads "New tab…" meanwhile. Before typing it offers the window's
  other pages, then Chromium's suggestions; the tab opens only once a place
  is chosen. A blank tab Chromium opens itself gives way to the pop-up.
- **Address field**: at rest Dia's breadcrumb, the site in medium weight,
  then " / " and the page's title, quiet. With the pointer on it, the whole
  address and the page's actions (bookmark, copy link, and in the toolbar
  split view) show; a saved page
  keeps its filled bookmark in the accent, which bursts into a ring and seven
  petals as it is saved and only settles as it is taken back. Copying a link
  there says so in place: a light passes over the address, and the two sheets
  close into a tick for two seconds. The note over the page is for links
  copied from the keyboard. In the toolbar it has no
  box at rest. Under the pointer a flat, faint tint of the toolbar's own
  colour comes up behind it, fully round, with no edge and no shine
  (`field_tint`). **(tested)** A secure page goes without saying; one that
  isn't is said in words before the address, in a colour that reads on
  whatever the toolbar wears (`warning_ink`). **(tested)** The bookmark saves into the
  Bookmarks Bar folder, so the page appears in the bar and the sidebar. With
  modal browsing on, Insert mode rings the field in `modeInsert`.
- **Address panel** (`address_panel.rs`, its sizes in `tokens/address_panel.rs`):
  a click opens the field into one rounded panel with room around it, over the
  buttons beside it, and the suggestions grow under it. The address never
  moves. A magnifying glass, or the icon of the page Return would open, sits
  before it, and every row lines up with it: icon under icon, title under
  text. **(tested)** A row is one line, its title then its address, quiet. What
  Return does is said only where it isn't simply to open the row: "Switch to
  tab", or "Open again" with Command held. The rest of the address Return
  would open shows selected after what is typed. There are no buttons under
  the list. The sidebar's field opens the same panel out over the page, at
  least 520 wide, without the icon, for which it has no room.
- **Results keep their place** (`results.rs`), in the address panel, the
  New Tab and ⌘L pop-ups, Echo's list and the compact window's. A row is known
  by what it leads to, not by its number: as the answer changes, one that is
  still there glides to its new place, one that isn't fades where it was, and a
  new one rises into its own. What is lit is a place in the list. It changes at
  once, for letters and arrow keys alike, and never travels with a row.
  **(tested)** A pointer that lies still doesn't take the choice over when
  rows move under it.
- **Tab switcher** (`tab_switcher.rs`, sizes in `tokens/tab_switcher.rs`):
  Control-Tab's panel is the address panel's sheet in the middle of the
  window, with every open tab in it and nothing else: no heading, no dimmed
  page, and the chosen tab filled with the Space's colour as a chosen
  suggestion is. **Grid** puts cards five to a row, their pictures 160 wide.
  With more tabs they shrink a little, then the panel gets taller, then
  pictures get flatter from the bottom, since a page is known by its top; only
  after that do rows get longer. **Vertical** is one column of rows, 54 tall
  and down to the address panel's 36 before a second column starts.
  **(tested)** Only a window too small for them all shows a part at a time.
  **(tested)** A chosen title isn't bold, so none moves.
- **Page controls** (`page_controls.rs`, sizes in `tokens/page_controls.rs`):
  a button at the end of the toolbar's address field opens one glass panel,
  276 wide, just under the toolbar. From the top: Share, Find and the page's
  size, with Float video and Mute while something plays; the extensions, each
  with a pin on hover that keeps it in the address field; how the site is set
  up (ad blocking, engine, permissions, hidden parts, the Space its links open
  in, keep awake); then the connection in words and "…", which unfolds what is
  used less. What is on wears the accent. The panel pours out of its button
  (`pour.rs`). On glass a light follows the pointer along the edges of its
  tiles (`torch.rs`). Held, − and + keep going, quicker and quicker, the
  number between them can be dragged, and at 25% or 500% it is knocked aside
  (`stepper.rs`). What can't be undone is held, not asked about (`hold.rs`):
  Forget fills under the press for 900 ms and says meanwhile what it will do,
  a short click only says "Keep holding", and with VoiceOver it asks as
  before. Clear data and deleting a saved Space work the same way. A page
  without a site to set up has only what applies to it,
  and a new tab only the extensions. With the address in the sidebar the site
  button and the Extensions popover stay as they were.
- **Bookmarks bar** (Settings > Appearance > Bookmarks: Always, New Tab only
  (the default) or Never): under the toolbar, or at the top of the card when
  there is none. The Bookmarks Bar folder with each page's icon, then Other
  Bookmarks as a folder.
- **Command-S** hides the tabs in either layout. The tabs keep still
  while the page's card glides over them, on a spring that never overshoots
  (`spring::dock_sidebar`: response 0.215 s; `dock_strip`, 0.13 s, on top);
  pressed again on the way it turns back from where it is. The card keeps
  its frame and round corners, and the traffic lights fade as one group as
  it reaches them. The page takes the card's size on every frame, so nothing
  jumps at either end; Chromium has one resize under way at a time, so a
  slow page takes fewer sizes and the card doesn't wait for it. On top, the
  card moves by whole points, the selected tab sinks 3 pt into the toolbar
  that covers it and the row fades over the last 6 pt
  (`edge_tabs::covered_strip`).
- **Hidden tabs** come out of the window's own edge, in the window's own
  colour: no plate, border or shadow of their own. The page's card gives
  way to them and keeps its round corners, under a soft shade along the
  side they meet. The pointer brings them out at the window's left edge (the
  top edge with tabs on top), a 3 pt strip (8 pt, `edgeStripWide`, when the
  window is away from the screen's edge, where the pointer does not stop by
  itself), or up to 24 pt past it (`edge_tabs::OVERSHOOT`). They take 150 ms
  each way, stay while the pointer is within 40 pt of them, and leave 200 ms
  after it does. Typing in the address, an open pop-over or menu, a tab's
  preview card under the pointer, a drag and resizing the sidebar all hold
  them. A pointer that was already at the edge when the tabs went brings
  nothing out until it has left the edge. **Keep open** in the sidebar's foot,
  or Command-S, docks them where they are: only the page moves.
- **Hover cards**: half a second's rest on a tab, a strip tab or a pinned
  tile shows its card (`HoverCardOverlay`): the whole title, the address and
  one-press actions in Dia's row of glyphs (pin, bookmark, split, mute, copy
  link; for a pinned tile that has left its page, back to it): 15 pt
  symbols on 24 pt squares that show a soft plate under the pointer
  (`IconButton` `card` size, `plate` look). There is one card for all the
  tabs: moving on to the next takes it along. It slides over while its words
  leave one way and the next ones come in from the other, its height follows,
  and its buttons hold still inside it. The card stays while the pointer is on
  it, and no tooltip shows on top of it. As Dia's does, it
  goes when the keyboard moves on: a tab opened, closed or switched to, the
  find bar opened, or keys typed.
- **Tooltips** (`TooltipLayer`, `IconButton`'s `tip` and `keys`): every icon
  button names itself after the same half-second rest, with its shortcut as
  keycaps and Merlin's Normal-mode keys on a second line. There is one for a
  whole window, and it glides from button to button in the same way
  (`glide.rs`). A pressed button's
  tooltip goes and stays away until the pointer leaves it. Under a sheet,
  dialog or peek only the controls inside it show tooltips
  (`TooltipCover`): hover reaches what is drawn over too.
- **Content card**: `contentBackground`, `radius.window`, `contentBorder`,
  `shadow.card`, inset 8 pt from the window edge (0 on the sidebar side).
- **Link address** in the page's bottom left corner, on a small solid plate
  (`link_pill.rs`): where the link under the pointer goes, the site in bold
  and the rest quiet, with an arrow for one that leaves this site. It waits
  160 ms, so nothing flickers as the pointer crosses a page, and from one
  link to the next it stays, its width following the new address on a spring
  while the words cross-fade. Under the pointer it moves to the other corner.
- **Page size** under the toolbar on the right (`zoom_pill.rs`), below the
  find bar when that is open: −, the size, + and Reset. It shows for 1.7 s
  after the page is zoomed, longer while the pointer is on it, and never for
  a size a site already had.
- **Find points** (`hop.rs`): over the page a 2.5 pt ring in the accent runs
  from the last match to this one, its front edge quicker than its back one,
  and is gone after 1.1 s, or as soon as the page is scrolled or clicked. The
  page glides to a match out of sight instead of jumping. Chromium says where a
  match is; WebKit doesn't, so there is no ring there, nor in a PDF or another
  site's frame.
- **Notes** over the middle of the page's foot (`note.rs`, `pile.rs`) say what
  was done, each with the button that undoes or changes it. Up to three show,
  each 8 pt above and a little smaller than the one in front; pointed at, up
  to five fan out. A note stays six seconds, which the ring round its × counts
  down and which stop while the pointer is on them.
- **A page with the whole screen**, a video or a game, is named by a 44 pt
  pill that drops from the top edge (`notices.rs`, `dropped.rs`): the site's
  icon, "tidewater.film is full screen" and the key that leaves, which goes
  down once by itself and can be pressed. It stays four seconds, longer while
  the pointer moves, and is back when the pointer comes to the top. Nothing on
  a page can cover it. Chromium's own notice takes over if this one doesn't
  come. The same pill asks for ⌘Q to be held with "Warn before quitting" on:
  it fills in 900 ms and drains when the keys are let go.
- **Split view's divider** (`divider.rs`): pointed at, the gap between two
  pages grows a 4 by 40 pt grip. Dragged, both pages follow, with the first
  one's share in a small pill, and it catches at a third, half and two thirds.
  A page held near its edge dims and shows its icon: let go with less than
  22% and the split ends; left with more, it clears again. A double click
  springs to half, arrow keys move it 5%.
- **The compact window** (`compact.rs`, `enlarge.rs`), over any app by a
  shortcut of your own: one pane from start to end. On Return the field grows
  into the window, what was typed making way for the window's bar, and the page
  comes in once it has something to show. Escape or × folds it back into the
  field with the words still there.
- **Status line** on a small solid plate over the page's bottom left corner:
  the current key mode, pending keys, and the keys that can follow an
  unfinished sequence. A command result or browser error appears there for
  five seconds. The page keeps its size as it comes (150 ms) and goes
  (100 ms).
- **A window not in front**: the shell turns an opaque, lighter tone
  (`shellInactive`) and the tabs fade back to 62% (`inactiveTabs`), as in
  Dia.
- **Menu bar**: the View menu starts with Merlin's own commands, as in Dia:
  Show Tabs in Sidebar, Show Tabs on Top, Hide Tabs, Open Split View and
  Show Address in Toolbar, checked and enabled from the front window's
  state (`useViewMenu`). The Window menu names each window after its active
  tab, and a new tab is listed as New Tab, never by its address.
- **Pop-up windows** (sign-in, payment) show only a 40 pt title strip with the
  site's security icon and host, then the page. They never look like a full
  browser window. While they load, the Tiles stand beside the host.

## Surfaces

Every raised surface is a `Panel`: one fill, a hairline edge and a shadow
from the surfaces, never one set by a component. **(tested)**
Settings › Appearance › Interface style controls the material. On macOS
26 or later, **Glass** gives each floating panel one plate of regular
glass with a soft outside shadow: no second blur, no colour layer, and no
glass on glass inside it. What a panel is for sets how much colour the
plate holds (`GlassRole`, from Ardia's glass roles):

| Role | Colour | Panels |
| --- | --- | --- |
| `Popover` | 65% | menus, page and site controls, Downloads, Extensions, hover cards, "Link copied" |
| `Command` | 70% | the New Tab and ⌘L pop-ups, suggestions, the find bar, the tab switcher, Settings' search |
| `Control` | 40% | the arrow of a swipe back or forward |
| `Page` | 20%, or 50% of a lighter grey in dark | Echo's field on a new tab page, which no website is ever under |
| `Sheet` | none | dialogs, over the dimmed window |
| `Sidebar` | 85% | the shell's colour where it blends within the window (vibrancy, not glass) |

The colour is white in light mode and `#2A2A2A` in dark. **Tint glass with
the space colour** leans it towards the Space's hue and never changes how
strong it is. **(tested)** macOS draws the same glass otherwise in the window
in front than in any other: over a dark page `Command` comes out darker than
the page in front (`#201215` over `#2E191F`) and lighter than it behind
(`#543D44`). Judge a tint in a window that is in front. The address field and its suggestions share a
single plate while it is typed in. **(tested)** Its chosen row takes the
Space's colour whether or not the glass does, only as strongly as its words
still read on it over a bright photo (`address_theme`). **(tested)**

Controls on the window's shell each have one clear plate, at half strength,
that brightens as they are hovered, pressed and selected (`control_plate`):
the pinned tiles, the sidebar's address field, the pill at the end of the
tab strip, the media player and the way back to a tab scrolled out of view. Tab preview actions have them too.
Everything else stays painted: the page, Settings' content, the library,
the toolbar with its address field and buttons, tab rows, tooltips, badges,
and the rows and buttons inside a glass panel.

Quiet words on a panel (details, hints, headings) stay close to its title's
ink (`panel_theme`): a panel can span the sidebar and a bright page, and
macOS draws a coloured tint thinner than a neutral one at the same
strength. **(tested)**

A dialog's plate has no colour, so more of the page shows behind its words
than anywhere else. They take pure white or black ink and its fields a
solid face (`sheet_theme`). Over a bright page in dark mode white reaches
only about 3.8:1 there, so keep a dialog's words few and never add a
quieter tone. **(tested)**

In **Classic**, panels use the solid background with a half-point edge
and a shadow. Reduce Transparency and Increase Contrast also switch off
glass and sidebar vibrancy without changing the saved style.

On macOS 14 and 15 there is no Liquid Glass and Settings hides the choice:
panels and controls are always Classic, while the window around the page
keeps the system's sidebar vibrancy of the stored style (Glass by default),
so the desktop still shows faintly through the tinted shell.

| Surface | Fill | Radius | Shadow | Blocks the page |
| --- | --- | --- | --- | --- |
| Popover (with arrow) | glass panel | `bubble` 12 | `popover` | No |
| Address panel | glass panel, no arrow | 24, its rows `panel` 16 | `menu` | No |
| Echo's field and its list | glass panel (`Page`), no arrow | 24, its rows `panel` 16 | `menu` | No |
| Tab switcher | glass panel, no arrow | 24, its cards `panel` 16, their pictures 8 | `menu` | No dimming; a press outside cancels |
| Page controls, Space colours | glass panel, no arrow | 20, its tiles 12 | `popover` | No |
| Downloads, a site's question, a favourite folder's panel | glass panel, no arrow | 20 | `popover` | No |
| Find bar | glass panel | pill | `popover` | No |
| Command bar, new-tab and ⌘L pop-ups | glass panel | 18 | `dialog` | No dimming; a press outside cancels |
| Dialog | glass, `surfaceDialog` | 18 | `dialog` | Yes, with `scrim` |
| Sheet (Settings, Library) | `surfaceSheetBody` / `surfaceSheet` | 16 | `dialog` | Yes, with `scrim` |

Popover content follows Ardia's downloads panel: popovers are 300 pt wide,
centred on their control with a 20 × 9 pt arrow pointing at it, and grow
out of the arrow (scale 0.94 to 1). The ones without an arrow show what they
belong to as they move: page controls, Space colours and Downloads pour out of
their button (`pour.rs`), a folder's panel grows out of its tile, and a
question's disc flies to the button that keeps the answer. A window that can't
composite native glass
paints its panels almost solid (`painted_panel`). An uppercase `MenuSection` label
(24 pt, with a quiet text action such as Clear), rows inset 6 pt with 10 pt
of padding and a 6 pt corner (text 16 pt from the edge), a `row` title at
13/16 and a `rowDetail` line at 11/14, a half-point `MenuSeparator` and a
quiet `MenuFooter` ("View all downloads ›"). A download row is 40 pt with
the file's Finder icon at 24 pt; Show in Finder appears on hover and the
rest is in its right-click menu. Its bar never stands still (`progress.rs`):
while the size isn't known a run of light crosses it, and once it is, the bar
flows from one report to the next. Full, a glint crosses it, it folds away and
a green tick draws itself on the icon. A finished file drags out of its row like
a file in Finder (`FileDragArea`), to the desktop, Mail or a page.

- **Loading**: a 2 pt bar in `tabLoading` runs along the address field's
  bottom edge, inset by the field's corner radius (`LoadingBar`): to 28% in
  320 ms, then creeping towards 90% over 9 s, then to 100% and fading in
  260 ms once the page has loaded. No spinners in tabs.
- **Waiting**, everywhere else, is the **Tiles** (`waiting.rs`), Merlin's only
  spinner: three rounded squares on a square of four places, one sliding into
  the empty one every 440 ms. 16 pt in rows, buttons and Peek, 32 pt at the
  foot of a list and in an extension's pop-up. When the wait is over they fly
  together into a tick, or shrink away as what was waited for comes in. With
  Reduce Motion they stand still and breathe. Words that are busy rest at 55%
  with a light passing over them; the next words roll into their place. A
  button that starts something waits in its own place (`carry.rs`): it says
  what it is doing, fills up as it comes along and ends in a tick.
- **Downloads button** uses the same Ripple drawing in both layouts; in the
  strip's pill it is a bare arrow, with the ring only while files arrive.
  The arrow dips into an open oval on hover unless Reduce Motion is on.
  While files arrive a 2 pt `ProgressRing` around the smaller
  arrow fills with their combined progress (circling until every size is
  known; muted while all are paused), with a count badge from two files up;
  it holds full for 900 ms as the last one finishes. A new download's Finder
  icon (40 pt) lifts off where the pointer was pressed, else the middle of the
  window, arcs to the button
  (across first, then up) shrinking to a third, and the button nudges as it
  lands (`flyTo`, `useNudge`). Reduced motion only fades the icon in place.
- **Tab drops**, as in Ardia: a tab dragged out of the tabs (24 pt past the
  strip or the sidebar, or out of the window) follows the pointer as a
  small card whose trailing symbol says what letting go does. Each pane on
  screen other than the tab's own slides in a drop zone from each edge
  (`dropZone*` roles: a frosted card with a dashed edge, a half symbol and
  "Add left/right split"); 110 ms later they grow, and the one the tab's
  footprint reaches takes the accent and leans towards the pointer
  (`zoneRect`, `zoneHit`). Let go there and the tab shows on that side of
  the pane, in one native command (`tabs.split` with `beside`). A strip tab
  comes forward when pressed, so when the dragged tab is the only page on
  screen its own pane offers a split with the tab used most recently
  before it (`splitPartner`, from the store's `recentTabs`). Elsewhere on
  the page, or outside the window, it opens in a window of its own under
  the pointer; over the toolbar or sidebar nothing happens. Sidebar rows
  also reorder by dragging up or down. The tab menu has Open in Split View
  (or Separate Split View for a tab in one) and Move to New Window.
- **Tab menu**: as in Ardia, every item carries an SF Symbol (macOS 27
  hides menu images unless an item asks, so Merlin's do). Rename Tab… gives
  the tab a name of its own, shown wherever its title would be, and Change
  Icon puts one of a set of symbols in place of the page's icon; both last
  as long as the window (`tabLooks`), and the menu offers the page's title
  and icon back.
Buttons are pills: `primary` is dark ink, `secondary` a soft wash.

Settings is a tall sheet (780 pt, shorter on a small screen) with its
sections in a sidebar under a search field; a search lists matching settings
across every section, and choosing one opens its section, scrolls to it and
lights it in the accent for a moment (`searchSettings`, `useLit`).

- **Settings › Appearance** shows its choices as pictures (`showcase.rs`): the
  colour schemes, where the tabs are, and Classic or Glass. They are painted,
  not kept as files (`scenery.rs`), on broad folds in the Space's own colours,
  by day and by night, and follow each other: what is chosen in one row shows
  in every row. Classic and Glass are the same small panel over the same
  place. A picture lifts under the pointer and leans with it, and one ring goes
  from the chosen one to the next. What only Glass has unfolds under it.
- **Pop-up choices** there are Merlin's own (`pop_up.rs`). The value unfolds
  into the list, its own row staying where the value was, and folds back round
  the one that is taken. They answer as the Mac's do: a click, or press, drag
  and let go; the arrow keys, Home and End; the first letters of a choice;
  VoiceOver.
- **A shortcut** is chosen on five keycaps that unfold under its setting and go
  down with the real keys (`keys.rs`). The caps that are missing hop, those
  another app has shake their heads, and what can be used flies into the
  setting's button.

The Library shows its sections as a segmented control beside its title, with a
search field under it. Its history folds repeat visits to the same page
within half an hour (a redirect, a reload) into one row (`foldRepeats`). Its
three lists have the same 40 pt rows, and the same can be done to them
(`library/shelf.rs`):

- **Picked**: pointed at, a row's icon gives way to a ring (`picking.rs`). Press
  it, or draw over several; Shift-click takes a range, Command-click one more,
  Command-A all, and Escape lets go. The washes of rows that touch grow into
  one. A bar comes up at the foot with what can be done (`foot_bar.rs`).
- **Swiped off** to the left with two fingers or the pointer (`swipe_off.rs`),
  red and a bin behind it. Past 92 pt the bin jumps and the trackpad ticks, and
  letting go there throws the row away. Not in the sidebar, where a swipe
  changes Space.
- **Undone**: what was taken out comes back for five seconds from the bar.
- **Filled in**: a list that takes longer than 150 ms to come has its rows'
  places from the start, with grey bars for their words and one light crossing
  them all, and each bar stretches to its words as they arrive
  (`skeleton.rs`).
- **Bookmarks** are walked into folder by folder (`walk.rs`): a folder's name
  flies from its row to the end of the path above the list, and back. A row is
  picked up after 4 pt and put down elsewhere, or in a folder (`row_drag.rs`).
- **History** has a ruler of its days at the right edge (`ruler.rs`), a mark
  for each, as long as the day was full. A press or a drag takes the list
  there; arrow keys step a day, Page Up and Page Down a week.

Overlays are layers inside the window, never separate windows: content <
sheets < dialogs < popovers < download activity.

## Which surface to use

- **Popover**: anything tied to a control. Popovers open downwards from
  controls in the top half of the window and upwards from the sidebar's
  bottom row. Extensions, an extension's own
  popup, recent downloads, address suggestions, and browser
  questions about the site: permissions, passwords, addresses and cards,
  translation, opening in an app, bookmarks and site information. Popovers
  close on a press anywhere outside them (including on the page), on Escape
  (the newest one first) and when the window loses focus. A browser question
  stays when the window loses focus; a press outside or Escape answers it
  with its own Done, Dismiss or Cancel, and one without such an answer
  stays until answered.
- **Native menu** (`NSMenu`): actions on a thing, such as a tab's right-click
  menu and its "…" button. Choosing one value of a few is not that: Settings
  has a pop-up of Merlin's own for it.
- **Dialog**: questions from the page (`alert`, `confirm`, `prompt`, leaving
  the page, and a site's HTTP sign-in, with its user name and password),
  attached to the top of the page; window questions (closing with
  downloads running, restarting to update) in the centre. A sign-in the
  site refused comes back shaking, saying so; its password goes only with
  the answer, never kept as a draft. An eye at the end of the password shows
  what was typed, the letters taking their dots' places one after another
  (`secret.rs`); it is hidden again as soon as the window isn't in front, and
  can't be copied while it is hidden.
- **Sheet**: Settings and the Library.
- **Status line**: command results and browser errors.

Only one popover is open at a time. A browser question takes the popover
layer, and the command menu waits until it is answered.

## Type

System font. `greeting` 52/56 in Georgia (the new tab page only), `display`
30/36, `headline` 20/26, `input` 17/22, `title` 15/20 semibold, `callout` 14
(`calloutStrong` medium, for popover row titles), `body` 13/18, `label` 12
medium, `caption` 11, `section` 11 semibold uppercase with wide tracking,
`group` 11 semibold sentence case, `mono` 12 Menlo. Components choose a
`Text` variant and a colour role; they never set a font size, weight or family
directly. **(tested)**

## Colour

Colours are named roles in `merlin-theme`'s `palette.rs`. Light mode uses
sage-tinted neutrals and a workspace-tinted window. Dark mode uses neutral
greys for its surfaces, with workspace colours for accents. Use
roles by purpose: `textPrimary`/`textSecondary`/`textTertiary` for text,
`fillHover`/`fillPressed`/`fillSelected` for interaction (`fillShell*` and
`tabHover` on the tinted shell), `buttonPrimary` for primary buttons,
`accent` only for focus, selection, switches and progress, and status roles
(`danger`, `warning`, `success`) only for status. Colour literals appear
nowhere else. **(tested)**

Text fields show no system focus ring: an idle field is a soft fill, an
editing one turns white with a hairline `borderDefault` edge, and selected
text uses the light `textSelection` wash. Single-line inputs size to their
text inside a centred row, never stretched, so the text sits in the middle.

## Space and shape

Spacing steps are 2, 4, 8, 12, 16, 24, 32 and 48 pt (`space`). Controls are
28 pt tall, buttons 30 pt pills, sidebar rows 34 pt, popover rows 32 pt,
icons 16 pt (13 pt small). Radii: controls 8, rows 9, fields and tiles 10,
cards and the window card 12, sheets 16, popovers and dialogs 18. Components
size and space only with tokens. **(tested)**

## Motion

All timings live in `merlin-theme`'s `motion.rs`. **(tested)**

- Popovers with an arrow: 150 ms in with `curve.enter`, 100 ms out with
  `curve.exit`, from 94% scale and 4 pt above.
- A panel that pours out of its button (`pour.rs`) is one pane of glass from
  the button's plate to its own place: wide on a spring of 0.34 s, tall on
  0.42 s, a little too far and back. Its rows land in it 34 ms apart. Closing,
  the rows fade in 90 ms and the glass is drawn back. Clicks count from the
  first frame.
- Whatever is closed goes back the way it came with what it showed still in
  it (`leaving.rs`: `use_held`), but takes no press from the moment it is
  closed (`Ghost`), so what is under it answers at once.
- A site's question leads with a disc whose symbol acts out what is asked, as
  it opens and every 2.6 s after (`asking.rs`). Allowed, a tick draws itself on
  the disc; blocked, a line strikes the symbol out; then the panel folds and the
  disc flies to the button that keeps the answer, which nods. Not now just
  folds. In other questions the button that says yes draws a tick and the
  question folds back 440 ms later. The answer itself goes at once.
- A row taken out of a list slides 30 pt to the side as it fades (220 ms) and
  the list closes up behind it 70 ms later (`departing`). Clear sends the
  rows off 45 ms apart, and the panel folds away with the last.
- Things in the middle of the window grow in from 92% on the `appear`
  spring while they fade in, and fade out in 150 ms: dialogs and sheets
  (`presence` with `springIn`), and centred pop-ups (`useEntrance`).
- Refused input shakes, as a wrong macOS password does: three swings of
  ±6 pt dying away over 0.35 s (`useShake`, `Shake`). The find bar shakes
  when a search finds nothing (its text turns red), and again on Return;
  the command menu shakes on a command it can't run; the group dialog on an
  empty or taken name; the Config File editor on a save that doesn't parse. With reduced motion it flashes red instead.
- Under a name, a password, a filter list's address or a config that won't do,
  a line unfolds with the reason and, where there is one, what would do
  instead as a button, which types itself in (`mistake.rs`). Typing anything
  folds it away.
- Drags that pass a limit rubber-band: the sidebar's edge past its minimum
  or maximum width gives less and less, and springs back carrying the
  drag's speed when let go (`rubberBand`, `springBack`); near the default
  width it snaps there. It drags the same while a hidden sidebar is out.
- Swiping back or forward with two fingers draws Merlin's own arrow, not
  Chromium's: a round chip comes in from the page's edge with the swipe,
  rubber-banded past its end. Once letting go would navigate, its arrow
  comes up to full strength on Glass, and it fills with the accent on
  Classic; let go there it pops and fades, short of it it springs
  back out (`SwipeArrow`, `useSwipeArrow`, the `history.swipe` event).
- Trackpad ticks (`tick`, NSHapticFeedbackManager; only Force Touch
  trackpads feel them): a dragged tab or tile reaching a new place, a tab
  leaving the tabs or reaching a drop zone, a favourite pinned by drag, the
  sidebar's edge snapping to its default width or reaching a limit.
- Row hover washes come in over 50 ms and leave over 200 ms (`useHoverFade`),
  as in Dia; a row's close button fades over 100 ms. A button's fill warms
  and cools the same way.
- What goes from one place to another reaches over (`reach.rs`): its front edge
  is on a quicker spring than its back one, so it stretches on the way and draws
  itself together as it lands. Switches, whose thumb can also be dragged and
  thrown; a segmented control's thumb; the ring round a chosen picture.
- A slider's thumb glides to where its track is clicked, and carries its value
  in a drop that trails behind it and leans while it is dragged (`slider.rs`).
  It catches on the usual setting with a tick, and past either end the track
  stretches a little, no further than its panel has room for, and springs back.
- As the pointer reaches a button its icon makes one small move of its own on
  the `pop` spring (`stir.rs`): a gear turns, a plus spins a quarter, arrows
  lean the way they point, books tilt. An × and anything that only says
  something stays still. A new symbol there needs its move in `Stir::of`.
  Twelve act out their job instead, once a visit (`act.rs`): a bell swings from
  its top, a moon rocks, a brush sweeps, a key turns. It is always the whole
  symbol that moves.
- A shortcut moves its button as a click would (`nudges.rs`): ⌘[ and ⌘] send
  the arrows off, ⌘R turns Reload and ⌘T spins the plus. ⌘[, ⌘] and ⌘R can
  belong to the page, so those wait until the tab has really set off.
- One highlight slides between the rows of a menu and of Settings' sections, on
  the `snappy` spring (`highlight.rs`). It jumps when
  the rows themselves change. The choice is made at once; only the highlight
  travels. In a list of results it doesn't even do that: it is simply there.
  The tab switcher's never travels behind the keys: a press within
  230 ms of the last, or one that changes row, puts it there in the same
  frame. An unhurried press to the tab beside glides, in under 90 ms
  (`keep_up`). **(tested)**
- A Settings section comes in from the side its row is on: from below for one
  further down, from above for one further up.
- The find bar drops in from the toolbar and goes back into it. Numbers roll
  digit by digit, up as they grow and down as they shrink (`roll.rs`): the
  find bar's matches, the page's size and unread counts.
- The keys that open links pop in one after another down the page, all within
  170 ms and never holding up a key; as one is typed the others shrink away,
  and the chosen one swells as it goes (`page_hints.rs`).
- The sidebar's Bookmarks unroll from under their heading as its chevron
  turns (`fold.rs`).
- A tab falling asleep loses its colour over 700 ms, and gets it back as it
  wakes. Its greys keep clear of the window's own shade, light or dark.
- A tab opened across the top grows out of the gap it makes and a closed one
  shrinks away while the others slide over, in 150 ms (`strip_motion.rs`).
- Another space's colour runs out over the window from the Space's icon as its
  tabs slide in, and one picked for it from where it was pressed: 760 ms, slow,
  fast and slow, behind a soft front 150 pt wide, icons and highlights turning
  as it passes them (`spread.rs`, `shell_wash.rs`). While it does, the window's
  backdrop is a small picture stretched up, one colour for every 12 pt. The
  shell of a space without colours has nothing painted to run over: to and from
  one it melts, and only its new tab page spreads. A colour that is dragged, and
  a site's own along the
  toolbar and its joined tab, melt over 250 ms instead (`melt.rs`); going from dark
  to light the icons change over where the new ink starts to read better, so
  they are never lost in the bar. Light and dark change all at once. The new
  tab page goes along with them (`worn.rs`).
- Tooltips and hover cards wait 500 ms, then go along with the pointer, and
  are there at once for
  300 ms after one closes. A hover card arrives as Dia's: it fades over
  100 ms while its scale springs from 92% (response 0.25 s, damping 0.75)
  out of its corner nearest the tab, and leaves on a quicker spring
  (`useHoverCardMotion`).
- Presses: an icon button's glyph dips to 96%, a labelled button's contents
  to 98.5% and a round button to 94%, on the `press` spring, which never
  overshoots (`usePressScale`). Rows and tiles, used all day, hold still and
  show a deeper fill instead, as in Dia.
- Things just made pop: a page's bookmark as it is saved springs up from
  nothing in its burst, and a newly pinned favourite tile from 135%, both on the
  bouncy `pop` spring (`useArrival`).
- Three big moments get petals in the Space's colours, 18 of them, thrown up
  from a seal that draws its tick (`joy.rs`, `petals.rs`, `seal.rs`): Merlin
  made the default browser, the end of an import, and the first start after an
  update. Never anything that happens every day.
- Lists have some give, with a trackpad (`give.rs`): past an end a list follows
  the fingers less and less and its rows draw apart, the further from that end
  the more, and they close up again with the speed they had. The tabs in the
  sidebar, the Library, Settings and Downloads.
- The address field opens into its panel over 170 ms on `enter` and folds
  back into place in 100 ms; the list grows and shrinks over 130 ms as its
  rows change. The address itself holds still.
- As a new tab opens in Echo or Keycap, a light in the Space's colour comes up
  round its bar over 280 ms and fades over 1.1 s, once for each tab. Quiet New
  Tab, Low Power Mode, private windows and a window not in front go without.
- A playing tab's three bars bounce at their own pace (380, 520 and 440 ms;
  `useEqualiser`) and rest at uneven heights when it stops.
- "Reduce motion" in Settings makes every transition instant: springs,
  slides and growth become cuts and fades, and shakes become a red flash.
  Icons, badges and buttons hold still, and what is closed or removed is gone.
  No petals, no ring round a match, no light over words.
- Merlin makes no sounds.

## Icons

Controls use SF Symbols tinted by role. Navigation uses chevrons, sidebar
extensions use `puzzlepiece` and Downloads uses a custom path. The current
Space uses a text title in the sidebar. The top strip and menus retain
Space icons. Settings uses Merlin's own set of symbols, including a window with its sidebar, a
switch, a closed eye, a no-entry sign, a speedometer, a box, stacked cards,
⌘, braces and the M. Native menus give each item a symbol, as Ardia's do. Every
small icon button (each ×, a row's mute) has the same 22 pt hover square. Page favicons are
fetched from Chromium as 2x PNGs into a fixed 16 pt slot (20 pt large) that
shows the globe until the image arrives, which then fades in over 100 ms, so
titles never shift. The question about where you are has a pin of Merlin's own,
since a drawn one can bounce. An icon that is all dark is drawn in `iconPrimary` in
dark mode, and one that is all light in light mode (`imageTone`). A page
without one shows the globe; bookmarks and
history rows ask for a page's icon by its address (`favicons.page`,
`PageFavicon`).

## Code layout

```
merlin-theme    tokens, motion, palette: the only colour, size and timing literals
merlin-state    the window store, actions and surface rules; no GPUI, no AppKit
merlin-protocol the engine bridge's types and vocabulary
merlin-ui       the component library
merlin-macos    AppKit, user defaults, native views and menus
merlin-abi      the C ABI with Chromium
merlin-shell    the executable and the features: tabs, omnibox, site, settings, …
```

Controls press through `merlin-ui`'s `press.rs`, which keeps their
pressed, hovered and focused state between frames.

Crates depend downwards only, and only `merlin-macos` and `merlin-abi`
touch AppKit or `unsafe` code. Components act through the shell, never on
the engine. **(tested)**
