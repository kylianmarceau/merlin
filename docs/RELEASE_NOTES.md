## Merlin 0.6.26

**Every part of Merlin moves and answers the same way, with a new Library and a
new look for Appearance.** Forty-three small things, from the tabs to Settings.

New:

* **See Appearance before you choose it.** **Settings › Appearance** shows
  Merlin itself in the colours, the glass and the tab layout you pick, so
  Classic and Glass, and Sidebar and Top tabs, are easy to tell apart.
* **A Library you can work in.** Pick several rows at once, or swipe one away
  with two fingers. **Undo** brings back what you removed for five seconds. Drag
  bookmarks where you want them, walk into their folders, and use the ruler
  beside History to go to a day.
* **Find points at the match.** The page glides to what you searched for and a
  ring shows where it is.
* **Links land in your tabs.** Open a link in the background and you see where
  it goes.
* **Move the line in split view.** Drag it to give a page more room, or all the
  way to end the split.
* **See how far a song or video is**, and drag to another place in it, in the
  sidebar's player and the floating video.
* **The Space and Downloads pill tells you more**: a download on its way, and a
  tab that is using your camera or microphone, with a way to stop it.
* **Full screen says whose page it is** and how to leave, in Merlin's own words.
* **See the password you typed** when a site asks for one in Merlin's own sheet.

Changed:

* Buttons, switches, sliders, menus and panels share the same motion. With
  **Reduce Motion** on, they stay still.
* One small spinner, three sliding tiles, everywhere but in tabs.
* Buttons that take a while show how far they are. What can't be undone, such as
  **Clear data**, is held down for a moment.
* A name, an address or a password that won't do says why.
* After an update, a note says so, with a link to what's new.

Fixed:

* **Warn before quitting** in **Settings › General** works again. It had done
  nothing since 0.6.0. If you left it on, Merlin now asks you to hold ⌘Q.
* A link from another app that one of your rules sends to a Space stays in that
  Space.
* Typing in **Search downloads** no longer restarts Merlin's interface.

Good to know:

* The ring in Find shows on Chromium pages, not on those shown in WebKit or in
  PDFs.
* The line in the player shows for pages that say how long their song or video
  is.
* The arrows beside your bookmarks are gone, now that you can drag them. Their
  keyboard shortcuts still work.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 through 0.6.25, open **Settings › General › Check Now** and
choose **Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/v0.6.26/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Merlin 0.6.25

**Read pages in your own language, make sites look the way you like, and see
every tab with Control-Tab.**

New:

* **Translation, on your Mac.** Open a page in a language you don't read and
  Merlin offers to translate it. The page is translated on your Mac, so what
  you read isn't sent anywhere. The first time you need a language, Merlin
  downloads it from Mozilla (14 to 48 MB). **Show original** brings the page
  back. The arrow beside it can always translate a language, or stop offering.
  Once you translate a site, its next pages are translated too, until you ask
  for the original.
* **Restyle a site.** Give it a colour, another font, bigger text or a dark
  page, and it stays that way when you return. **Hold to compare** shows the
  site's own look, and **Start over** goes back to it. Open **Page controls** at
  the end of the address, then **Restyle**. With the address in the sidebar,
  press the icon at the end of it. Hiding parts of a page is in there too.
* **Every tab in Control-Tab.** The switcher shows all your open tabs in a
  small panel, and the highlight keeps up however fast you press. Prefer a
  list? Choose the vertical layout in **Settings › General**.
* **A small window from any app.** Choose a shortcut in **Settings › General ›
  Open a compact window from any app**, then press it anywhere to search or
  open an address. ⌘O moves the page into a tab.

Changed:

* **Pinned tabs stay put.** A link to another site opens in a new tab.
* **You choose what Return does** when a page is already open: go to its tab,
  or open it again. It's in **Settings › General**.

Fixed:

* Signing in to Prime Video, and other sites that sign you in on a second
  address, no longer jumps to another engine halfway.
* Opening an address that was already waiting behind a WebKit page works.
* Windows that sites open, such as sign-in windows, show whose they are again.
* Switching to another app while the address bar's results are open no longer
  restarts Merlin's interface.
* Merlin no longer closes when your disk is nearly full and a page can't save
  its data.

Good to know:

* Restyle and the dark page work on Chromium pages, not on those shown in
  WebKit.
* Translation goes by way of English, so a page from German to French is
  translated twice and reads a little less well.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 through 0.6.24, open **Settings › General › Check Now** and
choose **Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/v0.6.25/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Merlin 0.6.24

**The new tab page matches the address bar, and the toolbar is calmer.** The
search field on a new tab is now the same rounded glass panel, and one button
holds everything you can do with a page.

On a new tab, in **Echo**:

* **Results open inside the field.** They have the address bar's rows, corners
  and glass, and the tulip's colours glow through the top edge.
* **The rest of an address fills in as you type.** Press Return to open it, or
  Tab to keep it and go on typing.
* **Open tabs say so.** They read **Switch to tab**. Hold ⌘ on the highlighted
  one and it reads **Open again**.

**Keycap**, **Merlin 98** and **Signal** look as they did.

In the toolbar, with the address there:

* **The address has the whole width.** Its box is gone until you point at it.
* **One button for the page.** At the right end, it opens a panel with share,
  find, zoom and mute, your extensions, ad blocking, the engine, permissions,
  hidden parts, the Space the site's links open in, and keep awake. **…** has
  printing, saving, passwords and forgetting the site.
* **Extensions live in that panel.** Point at one and pin it to keep it in the
  address bar.
* **Pages that aren't secure say so** in words, before the address.
* **With tabs on top, your Space and Downloads** share one small button at the
  end of the tabs.

On pages shown in WebKit, zoom, find, mute, print and save now work from
Merlin's own controls, and **Float video** puts a video in its own window.
VoiceOver reads how many matches Find has.

With the address in the sidebar, the buttons are where they were.

Still open:

* If you open an address from a WebKit page, and that same page is already
  waiting behind it in Chromium, nothing happens. Earlier versions do this too.
* If your Mac has less than 2% of its disk free and a page can't save its data,
  Chromium's low-storage warning closes Merlin. Until that is fixed, keep more
  than that free.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 through 0.6.23, open **Settings › General › Check Now** and
choose **Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/v0.6.24/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Merlin 0.6.23

**The address bar opens into one glass panel.** Click the address and the
field grows into a single rounded panel, with your results on one clear line
each. The address itself stays where it was.

New:

* **One panel instead of a list under the field.** Every result has its site's
  icon, its name and its address on one line. With the address in the sidebar,
  the panel opens out over the page, so long names have room.
* **The rest of the address fills in as you type.** It shows selected, right in
  the field. Press Return to open it, or keep typing to go past it. The first
  press of Delete removes only the part Merlin added.
* **Open tabs say so.** A page you already have open says **Switch to tab**. On
  the highlighted one, hold ⌘ and it says **Open again**.
* **⌘-click a result** to open it in a new tab.
* **Your Space's colour** tints the highlighted result.

**Clicking outside works differently.** One click now closes the address bar
completely. Before, it closed only the list and left you in the field.

Still open: if your Mac has less than 2% of its disk free and a page can't
save its data, Chromium's low-storage warning closes Merlin. Until that is
fixed, keep more than that free.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 through 0.6.22, open **Settings › General › Check Now** and
choose **Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/v0.6.23/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Merlin 0.6.22

**Merlin has a new logo: a tulip, painted in thick strokes.** It's the app
icon, it's on every new tab, and it replaces the falcon everywhere else.

New:

* **A new app icon.** A black tulip on white. If your Mac shows dark icons, it
  turns white on black.
* **Seventeen colours to choose from.** Go to **Settings › Appearance › App
  Icon**. Paper is the default, and there are Ink, Butter, Poppy, Blush,
  Raspberry, Sunshine, Tangerine, Parade, Mint, Cobalt, Lilac, Crocus, Snow,
  Terracotta, Queen of Night and Midnight. If you had chosen a falcon in a
  colour that is gone, you now have Paper.
* **A tulip on every new tab.** In **Echo** it comes up out of the search bar
  and opens, in your Space's colours. It leans towards the pointer, and closes
  while you type. **Keycap** has it on the key, **Merlin 98** has it in pixels
  instead of the globe, and **Signal** has it in dots.
* **Space colours show as tulips.** The twelve blends in the colour panel are
  small tulips now, each in the colours it would give you.

**Quiet New Tab** and **Reduce Motion** keep the tulip still, as they did the
falcon.

Still open: if your Mac has less than 2% of its disk free and a page can't
save its data, Chromium's low-storage warning closes Merlin. Until that is
fixed, keep more than that free.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 through 0.6.21, open **Settings › General › Check Now** and
choose **Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/v0.6.22/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Merlin 0.6.21

**Eight new ways to make the web yours, and ⌘S that works every time.** Fold
your tabs to a column of icons, take anything you don't like off a page, and
bring your spaces over from Arc.

**⌘S works differently now.** It folds the sidebar to icons instead of hiding
it. To hide it completely, as before, choose **Settings › Appearance › Hiding
the Sidebar › Hide it all**. Tabs along the top still hide completely.

New:

* **A sidebar of icons.** Press ⌘S and your tabs shrink to their icons. Point
  at them and the names slide out over the page.
* **Hide anything on a page.** Press `gz`, then type the letter on a part of
  the page or click it. The site stays without it until you put it back.
  **Bigger** and **Smaller** change how much goes, and **Undo** brings the
  last part back. You can also right-click and choose **Hide This**. The site
  button in the address field lists what you hid. This works in Chromium
  tabs, not WebKit ones.
* **Your spaces from Arc.** Go to **Settings › General › Bring your spaces
  from Arc** and choose which to bring. They arrive with their names, icons,
  colours, folders and tabs. The tabs load when you open them.
* **Pinned extensions.** Pin the extensions you use from the Extensions
  button. Their icons stay beside it, and you can drag them into order.
* **Your own blocking rules.** Add rules in uBlock Origin's format, or any
  filter list by its address, in **Settings › Blocking**. Each rule says in
  plain words what it does.
* **Links from other apps.** Choose where they open in **Settings ›
  General**, by the app that sent them or the site they go to: a new tab, a
  compact window or one of your spaces. **Try a link** shows which rule
  applies.
* **Peeks stay with their tab.** Go to another tab with a peek open, and it
  is still there when you come back.
* **Open a page twice.** When the address field finds a page you already
  have open, Return goes to that tab and ⌘Return opens it again in a new one.

Fixed:

* ⌘S sometimes did nothing. The page got it first, so a busy page, or one
  with its own use for ⌘S, could keep it. Merlin now takes it before the
  page. To use ⌘S in a web editor such as Figma, press Control-V for
  Passthrough mode, or add the site to `passthrough_sites` in `config.toml` to
  have it every time.

Still open: if your Mac has less than 2% of its disk free and a page can't
save its data, Chromium's low-storage warning closes Merlin. Until that is
fixed, keep more than that free.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 through 0.6.20, open **Settings › General › Check Now** and
choose **Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/v0.6.21/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Merlin 0.6.20

**Fixes more ways a page could close Merlin**, including sending your address
at a checkout, a delivery page or a sign-up. Update now.

Fixed:

* Sending a form with a full postal address in it closed Merlin. We have
  seen it from 0.6.11 to 0.6.19. Chromium tried to offer to save the address
  from a window Merlin doesn't have. Merlin no longer makes that offer.
  Addresses you already saved still fill in, and Merlin still offers to save
  cards.
* A page that asked to connect to a USB, HID, serial or Bluetooth device
  closed Merlin. Merlin has no picker for these devices yet, so pages now see
  them as unsupported.
* In rare cases, quitting or closing a window just after looking at hidden
  tabs could end in a crash.

Still open: if your Mac has less than 2% of its disk free and a page can't
save its data, Chromium's low-storage warning closes Merlin. The fix needs a
new engine build. Until then, keep more than that free.

0.6.19, released earlier the same day, fixed Merlin quitting when the mouse
moves over the bird on a new tab.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 through 0.6.19, open **Settings › General › Check Now** and
choose **Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/v0.6.20/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Merlin 0.6.19

**Fixes Merlin quitting when the mouse moves over the bird on a new tab.**
If you use Echo, the default new tab design, update now.

Fixed:

* Moving the mouse onto Echo's falcon, or pressing it, closed Merlin. It
  could look as if Merlin quit by itself soon after opening a new tab. The
  fault dates from 0.6.2 and needed the new tab's motion to be on.
* An error in Merlin's own interface while it answers the mouse, a key or a
  background task no longer closes the browser. The interface rebuilds
  itself and your tabs stay open. If an error keeps coming back, Merlin
  offers **Reload Interface**.
* Merlin could be reported as having quit unexpectedly after you quit it
  normally.

Merlin now writes errors in its interface to
`~/Library/Logs/Merlin/interface-errors.log`. The file stays on your Mac, and
helps if you report a problem.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 through 0.6.18, open **Settings › General › Check Now** and
choose **Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/v0.6.19/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Merlin 0.6.18

**Mix your Space's colours, and watch them everywhere.** A new colour panel
opens from any new tab, and hiding your tabs is now smooth from start to
finish.

* **Space colours.** Choose the palette button at the bottom right of a new
  tab. Mix up to three colours on the wheel, pick one of twelve blends or nine
  single colours, and set their strength, texture and direction. Shuffle
  tries something new, and ⌘Z or Undo takes a change back. The panel also
  switches light and dark, and moves your tabs to the side or the top. It
  opens by itself once, on your first new tab.
* **From any page.** Right-click a Space, then choose **Colour** and its
  **colours…** item to open the same panel.
* **One blend.** A Space's colours now flow into each other around the whole
  window instead of running in a line.
* **New tabs.** In Echo, the page, toolbar and bookmarks bar wear the full
  blend, and the falcon has a feather for each part of it. Its wing opens
  as the tab does, and a light runs round the search bar and meets at the
  bottom. After you press Return, the light keeps going until the page
  arrives. Reduce Motion, Quiet New Tab and Low Power Mode leave the
  movement out.
* **Hiding and showing tabs.** With ⌘S or the toolbar's button, the page now
  grows and shrinks along with the tabs, beside the sidebar and under top
  tabs. It used to jump to its new size at one end.

Fixed: hiding the tabs with the pointer resting on the window's edge could
bring them straight back out.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 through 0.6.17, open **Settings › General › Check Now** and
choose **Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/v0.6.18/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Merlin 0.6.17

**New tabs take on your Space's colour.** Every New Tab design now wears the
colour of the Space you are in, so the page belongs with the tabs around it.

* **All four designs.** In Echo, Keycap, Merlin 98 and Signal, the page,
  search field, text cursor and chosen suggestion follow the Space, light and
  dark. So does the falcon, except in Merlin 98. Text stays as easy to read
  in every colour, including your own mix.
* **Switching Spaces.** The page melts from one colour into the next along
  with your tabs. A colour you pick in Settings does the same.
* **A light as a tab opens.** In Echo and Keycap, a glow in the Space's colour
  comes up around the search bar and fades. Reduce Motion, Quiet New Tab and
  Low Power Mode leave it out.
* **Private windows** keep a grey page, whichever Space they came from.
* **Settings.** The New Tab design previews show your Space's colour.

Fixed: a new window could show squashed text for an instant as it opened.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 through 0.6.16, open **Settings › General › Check Now** and
choose **Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/v0.6.17/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Merlin 0.6.16

**Space colours work again, and Merlin answers everything you do.** Choosing
a colour now recolours your tabs and sidebar, and nineteen finishing touches
give clicks, shortcuts and panels a small response of their own.

* **Space colours.** Pick from nine: Neutral, Pink, Red, Orange, Yellow,
  Green, Blue, Purple and Plum. The colour belongs to the Space you are in and
  shows at once. Mix your own under **Customise**. New Spaces each start with
  a different one, and existing Spaces take the colour you had chosen in
  Settings.
* **Links.** Rest the pointer on a link to see where it goes, at the bottom of
  the page. An arrow marks links that leave the site.
* **Zoom.** Zooming a page shows its size, with buttons to go further or back
  to normal.
* **Find in page.** The bar slides out of the toolbar and its count rolls as
  you step through matches.
* **Buttons and shortcuts.** Icons move a little under the pointer, switches
  stretch as you press them, and ⌘R, ⌘T, ⌘[ and ⌘] move the button they
  stand for.
* **Lists.** One highlight glides between results in the command menu, the
  address suggestions, the tab switcher and Settings. Removed history,
  bookmarks and downloads slide away and the list closes up.
* **Panels and questions.** Menus, dialogs, Settings and the Library fold away
  instead of vanishing. Allowing a site's request shows a tick first.
* **Downloads.** Progress flows instead of jumping, and a finished file gets a
  green tick.
* **Tabs.** Sleeping tabs keep their icon in grey instead of a blank square,
  unread counts bounce as they grow, and a site's own colour melts into the
  toolbar.
* **Link keys and bookmarks.** The letters for opening links pop in one after
  another, and the sidebar's bookmarks unroll from their heading.

Fixed: rows in the Library were only as wide as their text, so dates and
buttons sat right beside it.

Reduce Motion makes all of these changes instant.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 through 0.6.15, open **Settings › General › Check Now** and
choose **Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/v0.6.16/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Merlin 0.6.15

**The hidden sidebar now slides out as part of the window.** Point at the
edge and your tabs come out in the window's own colour while the page makes
room, instead of floating over it in a separate panel.

* **Hide and show.** Press ⌘S and the page glides over the sidebar. Press it
  again midway and it turns back. A thin frame stays around the page while
  the sidebar is hidden.
* **Keep open.** While the sidebar is out, choose **Keep open** at the bottom
  to leave it there. Your tabs stay exactly where they are.
* **It waits for you.** The sidebar stays out while you use a menu, a pop-up
  or a tab's preview card, and while you drag its edge to resize it. Moving
  slightly past the window's edge no longer loses it.
* **Tabs along the top.** Hidden top tabs come out the same way. Tabs slide
  as you open and close them.
* **Spaces and key hints.** A Space's colour fades in as you switch. Key hints
  float over the corner of the page, which no longer changes size for them.

Fixed: the selected tab's title was hard to read when hidden top tabs came
out, and hiding the sidebar could leave a tooltip behind on the page.

Reduce Motion makes all of these changes instant.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 through 0.6.14, open **Settings › General › Check Now** and
choose **Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/v0.6.15/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Merlin 0.6.14

**Downloads moves to the top of the sidebar, with a clearer icon.** The
button is now an arrow in a circle beside the Space name, and your tabs get
the room the bottom bar used to take.

* **Downloads.** The circle fills as files arrive, with a count when there
  is more than one. Click it and the list drops down from the button.
* **More.** The ••• menu sits beside Downloads. In a narrow sidebar, or with
  the address bar in the sidebar, it stays at the bottom.
* **Private windows.** Downloads moves up here too. The command menu,
  Library and Settings stay at the bottom.

With tabs along the top, only the Downloads icon changes.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 through 0.6.13, open **Settings › General › Check Now** and
choose **Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/v0.6.14/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Merlin 0.6.13

**Smoother motion and clearer glass throughout the browser.** Buttons, tabs
and pop-ups now respond to every click, and each glass panel uses a strength
chosen for what it does.

* **Pop-ups and clicks.** The New Tab pop-up and command bar spring in and
  out, and their lists resize smoothly. Buttons visibly press, even on a
  quick click. Reload’s arrow turns, then becomes Stop while a page loads.
* **Tabs.** Sidebar tabs slide into place as you open and close them.
  The highlight glides to the tab you pick. To turn that off, use
  **Settings › Appearance › Glide to the tab you pick**. When the current
  tab is scrolled out of view, a button takes you back to it. Press Escape
  to cancel a drag, or drop a link on the sidebar to open it behind the page.
* **Pages.** Split view now shows both pages at once, and a click selects a
  side. Link previews open out of their link and close with Escape.
* **Sidebar player.** Point at it for previous, next and mute. Long titles
  scroll. A tab you mute there stays in the player so you can unmute it.
* **Glass on macOS 26 or later.** Menus, dialogs, address suggestions, the
  find bar and the tab switcher share one consistent look, with stronger
  small text. The **Transparency** and **Dropdown blur** sliders are gone.
  Merlin now sets both for each panel. Your tint settings still apply.

Classic remains available, and Reduce Motion keeps the new animations still.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 through 0.6.12, open **Settings › General › Check Now** and
choose **Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/v0.6.13/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Merlin 0.6.12

**Faster keyboard previews and less memory held by idle pages.** Merlin
shows the selected tab sooner as you move through the switcher. It also
prepares newly opened command and address fields for the next screen update.

* **Large tab strips.** Opening or closing neighboring tabs together sends
  the changed rows to the interface in one update. Unchanged rows and
  favicon data can be reused.
* **Graphics.** Paused 2D and WebGPU canvases can release spare images.
  Hidden WebGL tabs keep their buffers during quick switches and can
  release unused ones after two seconds. A page may need an extra moment
  to redraw when you return.
* **Memory.** Merlin uses read-only font data where available and smaller
  caches for web workers. It also releases distant offscreen tiles after
  scrolling stops.

See the [measurements and tradeoffs](https://github.com/kylianmarceau/merlin/blob/v0.6.12/docs/gpui/efficiency-trials.md)
for the development builds used to test these changes.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 through 0.6.11, open **Settings › General › Check Now** and
choose **Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/v0.6.12/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Merlin 0.6.11

**Open more tabs with less memory.** New Start tabs use Merlin’s native
interface without loading an empty webpage. When you type an address,
Merlin starts preparing that tab to load the page.

* **Resume a session.** With Memory Saver on, Merlin prioritizes the
  active page and leaves most background pages unloaded. Imported tabs
  also wait until you visit them. The first visit may take longer
  because the page may need to load from the network.
* **Switch tabs and Spaces.** Merlin updates only the tab rows that
  changed and releases graphics resources from hidden windows. It
  keeps recently visited pages available longer under memory pressure.
* **Browse large libraries.** Downloads load in batches. History,
  bookmarks and tab icons do less work for items outside the window.
* **Choose a Start page.** Echo, Keycap, Merlin 98 and Signal now follow
  the light or dark appearance, including their previews in
  **Settings › Appearance › New Tab design**.

See the [performance measurements](https://github.com/kylianmarceau/merlin/blob/v0.6.11/docs/gpui/runtime-measurements.md)
for test conditions and tradeoffs. These results compare development builds
before and after the optimizations.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 through 0.6.10, open **Settings › General › Check Now** and choose
**Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/main/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Merlin 0.6.10

**Adjust how much of the page shows through dropdowns.** On macOS 26
or later, select **Glass** in **Settings › Appearance**. The new
**Dropdown blur** slider starts at 80%. Raise it to soften text behind
menus, or lower **Transparency** to let less of the page show through.
Both sliders now follow your pointer throughout a drag.

* **Address suggestions** join the address bar in a single panel in both
  tab layouts. The sidebar field widens while suggestions are open, then
  returns to its usual size.
* **Downloads, Extensions and site controls** use the same blur setting.
* **Pinned and selected tabs** pick up the Glass treatment in both layouts.
  Your Space colours and tint settings carry through when you switch.

Classic remains available. Reduce Transparency and Increase Contrast turn
off Glass without changing your saved preference.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 through 0.6.9, open **Settings › General › Check Now** and choose
**Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/main/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Merlin 0.6.9

**Selected pins are easier to spot in top tabs.** The active pin now
has a coloured ring and tint, just like a selected sidebar pin. It uses
the site's colour when available and your accent colour otherwise.
The ring stays visible even when you turn off the glow in Appearance.

The pinned group, regular tabs and address bar keep their positions.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 through 0.6.8, open **Settings › General › Check Now** and choose
**Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/main/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Merlin 0.6.8

**A quieter sidebar.** The current Space name and a small chevron sit
beside the window buttons. Click the name to switch or create a Space.
Right-click to change its name, icon or colours.

* **Pinned tabs** each have their own outlined tile. Rows adapt to the
  sidebar width by default, so five pins fit in a row of three and a
  centred row of two. Merlin keeps your choice if you turned this off.
* **Selected tabs** have a rounded highlight with a fine border. Your
  Space colours show through, and the glow follows your Appearance settings.
* **Top tabs and the address bar** keep their layout and position.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 through 0.6.7, open **Settings › General › Check Now** and choose
**Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/main/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Merlin 0.6.7

**Switch Spaces from the sidebar header.** Click the Space name beside
the window buttons to switch or create a Space. Right-click it to rename
it, change its icon or edit its colours. Wider sidebars show up to two
other Spaces for one-click switching.

* **Sidebar** groups pinned tabs on one background, shows ⌘T beside New
  Tab and keeps the address bar in place.
* **Downloads** has a new Ripple icon in both layouts. The arrow dips on
  hover and the ring shows progress as files arrive. Reduce Motion keeps
  the arrow still.
* **Appearance** carries your Space colours through layout changes and
  into hidden bars when they slide into view. The open settings panel
  follows along when you switch between side and top tabs.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 through 0.6.6, open **Settings › General › Check Now** and choose
**Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/main/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Merlin 0.6.6

**A smoother address bar and better spacing throughout Merlin.** The blue
loading bar now fades smoothly as it moves. Clicking the address keeps
the text at the same size, with the beginning of a long URL in view.

* **Settings** keeps previews, switches and selection outlines aligned, even
  in narrow windows. Search takes you to the matching control and Back
  restores your search.
* **Tabs** scroll fully into view when selected. Closing a background tab
  in the sidebar keeps you on the current page.
* **Navigation** shows history when you hold Back or Forward. Control-T
  respects text editing in a page.
* **Downloads and extensions** open next to their buttons. Long filenames
  leave room for actions, and extension popups fit their contents.
* **New Tab** fits search suggestions into smaller windows across all four
  designs.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 through 0.6.5, open **Settings › General › Check Now** and choose
**Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/main/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Merlin 0.6.5

**Meet Merlin on your first launch.** A 12-second film follows the Golden
Record to the Pale Blue Dot. Watch, pause, mute or skip it. The film and
setup run offline. With Reduce Motion on, the film waits for you to play it.

Try top tabs or a sidebar, switch themes, choose a Space colour and see all
four New Tab designs in a live preview. Choose your search engine, privacy
settings and shortcuts, then review your choices before you start browsing.
You can also use the defaults.

Bringing data from another browser is optional. Choose a profile and select
bookmarks, open tabs or up to 90 days of history. Saved passwords and cookies
stay in the original browser.

**Already using Merlin?** Updating skips setup and keeps your profile.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 through 0.6.4, open **Settings › General › Check Now** and choose
**Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/main/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Merlin 0.6.4

**New-tab suggestions now match your design.** Echo keeps results inside
the search field and glides between rows. Keycap gives each result a
numbered key. Press ⌥ and the number to open it. Merlin 98 uses a classic
inset list with pixel icons. Signal marks the selection with a dotted arrow.

The extra row of shortcuts is gone. Matching open tabs still appear in the
results. Choose a design under **Settings › Appearance › New Tab design**.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 through 0.6.3, open **Settings › General › Check Now** and choose
**Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/main/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Merlin 0.6.3

**Keyboard shortcuts work straight after a search.** Press ⌘S to toggle
the tabs, ⌘T to open a new tab or ⌘K to open the command bar. You can do
this while the result is loading, without clicking the page.

**Hold Control and tap Tab to preview tabs.** Repeated taps move through
the cards, even when they arrive before the next frame. Shift-Tab goes
back, Escape cancels and releasing Control opens the highlighted tab.
You can also click a card or press Return. Control-T opens the switcher
from a Chromium page in Normal mode.

Under **Settings › General › Tabs and links**, choose recent tabs or tab
order. **Control-Tab timing** gives you three choices.

* **On Control release** previews tabs until you let go of Control. This is the default.
* **On Tab release** opens each tab when you lift your finger from Tab.
* **Immediately** switches on each Tab press.

This update also fixes a crash when opening clickable rows in Downloads.

### Install or update

Merlin requires an Apple Silicon Mac with macOS 14 Sonoma or later.
From 0.6.1 or 0.6.2, open **Settings › General › Check Now** and choose
**Update and Restart**. This build uses the same release certificate.
From 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier, quit Merlin and
[replace the app manually](https://github.com/kylianmarceau/merlin/blob/main/docs/RELEASE.md#direct-download)
once.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).

## Previous releases

## Merlin 0.6.2

**Echo is the new default when you open a tab.** The blue wings fold as
you type. The search field stays at its familiar height, even when
suggestions open.

Choose a design in **Settings › Appearance › New Tab design**. You can
preview all four there, and Merlin remembers your choice.

* **Echo** pairs the falcon with a dark search field.
* **Keycap** turns the search field into a key that presses down as you type.
* **Merlin 98** opens a classic grey dialog on a teal desktop. Close the
  dialog and start typing to bring it back.
* **Signal** turns a dot-matrix wordmark into a waveform as you type.

All four use your existing search engine. Tab and file shortcuts appear
with suggestions. For less motion, turn on **Quiet New Tab**. If ⌘T opens
a pop-up, turn off **Open new tabs as a pop-up** in the same section to
see the full page.

New installations now open directly to the browser. The setup tour has
been removed.

### Install or update

Merlin requires an Apple Silicon Mac running macOS 14 Sonoma or later.
From 0.6.1, open **Settings › General › Check Now** and choose **Update
and Restart**. If you're on 0.6.0, 0.6.0-beta.1 or 0.5.31 and earlier,
quit Merlin and [replace the app manually](https://github.com/kylianmarceau/merlin/blob/main/docs/RELEASE.md#direct-download)
once. This build uses the same release certificate as 0.6.1.

[Track the Chromium update](https://github.com/kylianmarceau/merlin/issues/10)
or [report a problem](https://github.com/kylianmarceau/merlin/issues).


Merlin 0.6.1, a keyboard-driven browser for macOS built on Chromium.

> **Installed 0.6.0? Install 0.6.1 manually once.** 0.6.0 was published
> without Merlin's release certificate, so it can't update itself, and
> **Update and Restart** in 0.5.36 refused it. 0.6.1 is the same browser,
> signed with the certificate again: quit Merlin with **⌘Q**, open the disk
> image below and choose **Replace**. From 0.5.36, **Update and Restart**
> works as usual.

> **A new interface.** The sidebar, tab strip, address field, palette,
> Settings, Library and setup are now drawn by a native shell written in
> Rust with GPUI, in place of the React Native one. The pages, your data and
> your settings are the same. If you ran 0.6.0-beta.1, this release has the
> same interface; install it manually once, as from 0.6.0.

> **Going back to 0.5.36.** Quit Merlin with **⌘Q**, [install the 0.5.36 disk
> image](https://github.com/kylianmarceau/merlin/releases/tag/v0.5.36)
> manually and choose **Replace**. **Update and Restart** never installs an
> older version. Both versions read the same browser profile and the same
> interface settings, so your tabs, Spaces, bookmarks, history, saved
> passwords, workspaces and configuration come back as you left them.

**Requirements:** a Mac with Apple Silicon (M1 or later), macOS 14 Sonoma
or later. Intel Macs, Windows and Linux are not supported.

## What's new in 0.6.1

* Signed with Merlin's release certificate, as 0.5.36 was, so updating
  keeps your saved passwords, cookies and camera and microphone
  permissions without asking again, and **Update and Restart** works. The
  browser itself is unchanged from 0.6.0.

## What's new in 0.6.0

* **A native interface.** Everything around the page is drawn by Merlin's
  own Rust shell, on the GPU, with no JavaScript engine behind it. It opens
  the command field in about a quarter of the time (35 ms against 128 ms
  from `:` to typing, in our tests), keeps its memory flatter over long
  sessions, and looks and behaves as before.
* **Small differences you may notice:**
  * The text cursor stops blinking ten seconds after you last typed or
    moved it, and a window in the background shows none, to save energy.
  * Pop-overs grow from their middle rather than from their arrow, and
    text is drawn without the extra letter spacing some labels had.
  * Faded edges at the ends of the tab strip and scrolled dialogs are cut
    instead.
  * Setup's preview shows your choices at rest instead of playing small
    scenes, and its pages fade as they pass.
  * With VoiceOver, the actions menu on sidebar rows is missing; their
    keys still work. In very long tab lists, VoiceOver reaches the rows
    drawn on screen and either side of them, the active one among them.
* **Fixed along the way:** the hover state of a button or Settings row
  with a tooltip, and a crash when macOS asked a text field for more text
  than it had.

This release uses Chromium 159.0.8154.34, the same engine as 0.5.36,
0.6.0-beta.1 and 0.6.0.

These browser binaries passed 223 end-to-end tests in an isolated copy.
0.6.0-beta.1, with the same interface, kept bookmarks, history, cookies,
workspaces, a saved credential in the test keychain, a custom scroll
setting and a Space with its own data when it replaced 0.5.36 in a
disposable profile, and when 0.5.36 replaced it. Fresh-account
installation, real keychain and permission retention, and installation on
macOS 14 Sonoma are awaiting hands-on verification.

## Merlin 0.5.36

> **Updating from 0.5.31 or earlier? Install manually once.** Since 0.5.32, Merlin
> is signed with a new release certificate, because the previous one was lost.
> From 0.5.32, **Update and Restart** works as usual. In earlier versions it
> reports that the download doesn't match Merlin's release signature.
> Quit Merlin completely, then [install the disk image manually](https://github.com/kylianmarceau/merlin/blob/main/docs/RELEASE.md#direct-download)
> and choose **Replace**. With Homebrew, run `brew upgrade --cask kylianmarceau/tap/merlin`.
> Your browser data is kept. On first launch, macOS asks once whether Merlin can
> use its keychain item: enter your login password and choose **Always Allow**.
> Camera, microphone and other permissions need to be granted again. Later updates
> work from Settings as before.

**Requirements:** a Mac with Apple Silicon (M1 or later), macOS 14 Sonoma
or later (raised from macOS 13 in 0.1.0-beta.1). Intel Macs, Windows and Linux are not supported.

## What's new in 0.5.36

* **Instant Picture in Picture.** Video keeps playing as it floats out
  immediately when you switch tabs. On a WebKit page, switching back while
  the video is floating out returns it to the page immediately.

* **Reopen a closed Space.** `:space close` keeps the Space’s data.
  Reopen it with `:space go` and its name. Permanent deletion asks for
  confirmation and tracks cleanup in both page engines.
* **Private windows respect Spaces.** Private WebKit windows share sign-ins
  within their originating profile until its last private window closes.
  Changes to site engine choices and favourite folders stay in that private session.
* **Less work at rest.** New Tab artwork settles after its entrance. Quiet
  New Tab in Appearance keeps it still from the start. The welcome film
  releases its graphics resources while it waits for input.
* **More control over tab memory.** Restored background WebKit pages load
  when selected. Eligible background tabs have a Sleep This Tab action.
  Keep Tab Awake exempts a tab from automatic sleep. Refresh the sleeping
  tab count in Performance settings to see how many tabs are asleep.
* **Clearer WebKit site controls.** Forget a site from its address menu.
  When a download needs Chromium, choose Retry Download in Chromium. The
  destination may ask you to sign in again.
* **A shorter route through setup.** Start browsing with defaults from the
  first setup question. Automatic update checks are optional, and the main
  menu shows when an update is available. Settings and Library keep the
  covered page out of the accessibility tree while the sheet is open.
* **Lighter large libraries.** Library renders rows as they come into view.
  Switching tabs reuses the recent-download list, and disabling global
  blocking releases the filter matcher.

This release uses Chromium 159.0.8154.34. The package’s Build info
records the engine freshness check and the source and binary identities.
All 47 native content-blocking browser tests and all 23 native modal
browser unit tests passed on Apple Silicon.

These browser binaries passed 210 end-to-end tests in an isolated copy,
including desktop downloads and Picture in Picture. Replacing the public
0.5.34 app in a disposable profile preserved bookmarks, history, workspaces,
a saved credential in the test keychain and a custom scroll setting.
Fresh-account installation, real keychain and permission retention, and
installation on macOS 14 Sonoma are still awaiting hands-on verification.

On a 16 GiB M2, the resting welcome screen used 249 MiB, down from 794 MiB
on 0.5.34. After the New Tab entrance finished, CPU use fell from 8.38% to
0.52% of one core. The 100-tab workload used 2,417 MiB against 2,400 MiB on
0.5.34. Five warm launches took a median 665 ms to show a window, compared
with 604 ms on 0.5.34. These measurements used local pages on AC power.

## What's new in 0.5.34

* **Address suggestions that put the site first.** Suggestions in the
  address field, on the new tab page and in the new-tab pop-up are now
  ordered as Ardia's command bar orders them. Type the start of a site
  you've visited, such as "netfli", and the field completes to
  netflix.com, so Enter opens it. A page whose title or address clearly
  matches what you typed also opens on Enter. Below the search for your
  text come your matching pages and open tabs, then up to two sites the
  search engine suggests, then up to four suggested searches. Searches no
  longer push the site you meant to the bottom of the list.
* **Enter switches to an open tab.** When the top suggestion is a page
  already open in another tab, Enter in the address field switches to it,
  as clicking that row does.

The separate Chromium `browser_tests` binary was unavailable for this release.

## What's new in 0.5.33

* **Downloads opens cleanly over the command palette.** Opening Downloads,
  or another sheet, right after a palette such as Bookmarks could leave the
  palette on top of the sheet. The palette now always closes first.
* **The space button moves to the end of the tab strip.** With tabs across
  the top, the button that shows and switches your space now sits after the
  tabs, beside Downloads, instead of before the first tab.

The separate Chromium `browser_tests` binary was unavailable for this release.

## What's new in 0.5.32

* **A new tab page in your space's colour.** The painted falcon is now drawn
  cleanly at full detail and takes the colour of your space, keeping its
  brush strokes in any colour, including one you mix yourself. Behind the
  frosted search card, two faint fields of the same colour drift slowly
  over a fine grain. With Reduce Motion they stay still.

The separate Chromium `browser_tests` binary was unavailable for this release.

## What's new in 0.5.31

* **A new first-run scene on Mars.** Wind lifts fine sand from the dunes and
  sweeps it into the interactive Merlin falcon. Drag through the grains or
  scroll into setup. The setup text uses IBM Plex Mono.
* **A clearer path through setup.** Start with a familiar browser preset,
  see your choices in the live preview, and scroll back to revisit a question.
* **More control over browser imports.** Choose a browser profile and which
  categories to import. Merlin shows what was brought over and which imports
  can be retried.

The separate Chromium `browser_tests` binary was unavailable for this release.

## What's new in 0.5.30

* **Tooltips and tab cards no longer stay on screen.** Moving the pointer
  quickly across a button or tab could leave its tooltip or hover card
  showing until you hovered that control again, even in full screen. They
  now close as soon as the pointer moves on, and when the window resizes or
  goes to the back.
* **The empty tab strip moves the window again.** With tabs across the top,
  a click to the right of the tabs selected the last tab, and a click between
  or just above tabs selected a tab instead of dragging the window. That
  space now moves the window, and a double click zooms it as the title bar
  does.

The separate Chromium `browser_tests` binary was unavailable for this release.

## What's new in 0.5.29

* Permission prompts, menus and notifications now use a consistent glass backing. A sidebar edge no longer leaves a stripe across a popup at the default transparency.
* Long Chromium and WebKit prompts scroll on small windows, keeping the answer field and action buttons in reach.
* This release includes fixes for startup, quit and window restoration, and improvements to the tab switcher.
* The new setup opens with an interactive flight over an original snowfield, then guides you through browser preferences and import.

The browser audit passed 194 end-to-end tests across 30 modules on Apple Silicon. The separate Chromium `browser_tests` binary was unavailable for the audit.

## What's new in 0.5.28

* **Fixed consecutive in-app updates.** Merlin clears quarantine from each
  verified replacement so macOS can reopen it from Applications and the
  updater can run again. If you use 0.5.26 or 0.5.27, install this release
  manually once. Quit Merlin completely before replacing the app. Your
  browser data is kept. [Manual update and recovery steps](https://github.com/kylianmarceau/merlin/blob/main/docs/RELEASE.md#repairing-an-update)

The separate Chromium `browser_tests` binary was unavailable for this release.

## What's new in 0.5.27

* **Chromium 159.** Merlin now runs on Chromium 159.0.8154.34, the current
  Mac Stable release, up from 157. This brings two versions of Chromium's
  security fixes and web platform updates.
* The find bar in Chromium's own windows (app and DevTools windows) now uses
  Chromium's standard look. Merlin's browser windows keep their own find bar.

The separate Chromium `browser_tests` binary was unavailable for this release.

## What's new in 0.5.26

* **Update Merlin from Settings.** Open **Settings › General**, choose
  **Check Now**, then **Update and Restart**. Merlin verifies the GitHub
  download and reopens after installing it. You can turn on **Check for
  updates automatically** to check every eight hours while Merlin is open.
  Install 0.5.26 once with Homebrew or the disk image to get the button.

The separate Chromium `browser_tests` binary was unavailable for this release.

## What's new in 0.5.25

* **Fixed a tab crash on reload or link navigation in Outlook on the web.** The fix applies to sites whose web workers make synchronous requests through a service worker. Normal reload works with Merlin's ad blocker enabled.

## What's new in 0.5.24

* **A new opening film.** Merlin now opens with Lighthouse Point, a painting that moves: the lighthouse beam sweeps over the sea at nightfall, the waves catch its light, and a falcon flies in and becomes Merlin's mark. It keeps the opening's familiar sound, now with the falcon's wingbeats. **Mute**, **Skip intro** and **Replay intro** work as before.

## What's new in 0.5.23

* **Redesigned Settings.** Press ⌘, to open a searchable sidebar with illustrated categories, grouped controls, and Back and Forward buttons. Appearance shows previews of colour schemes and interface styles. Existing preferences carry over.

## What's new in 0.5.22

* **Spaces with their own data.** A space can keep its own logins and cookies, history, passwords, bookmarks, extensions and favourites, as in Arc. Sign in to your work accounts in a Work space and your own in Personal, in the same window. Choose **New Space with Its Own Data** from a space's menu, or turn on **Keep its own data** when you name a new space. Spaces can share data, and settings stay the same in every space. Deleting the last space that uses some data deletes that data too.
* **A new setup.** Setup's cards, choices and buttons are redrawn, each choice says what it does in one line, and a live Merlin window beside them shows your choices as you make them: tabs in the sidebar or along the top, your favourites and the window's glass.
* **The command-line tool is now `merlin`.** It was `browserctl`. Choose **Install Merlin CLI** in setup, or follow [Install the CLI](https://github.com/kylianmarceau/merlin/blob/main/docs/RELEASE.md#install-the-cli) if you finished setup already, and change any scripts or editor mappings that call `browserctl`.

## What's new in 0.5.21

* **Consistent extension pop-ups.** The permission prompt and installed notice use Merlin’s glass surface throughout, so their text and controls sit on one panel.
* **Command-S toggles tabs again.** Use it to hide or show the tab bar or sidebar.

## What's new in 0.5.20

* **Aligned controls in sidebar mode.** The sidebar toggle, Back, Forward, and Reload sit above the page, level with the three macOS window buttons. The address bar follows your placement setting.

## What's new in 0.5.19

* **Long addresses and searches stay inside the field.** On the New Tab page and in the pop-up, the field scrolls horizontally as you edit. Long suggestions end in an ellipsis, with short labels such as “Search” still visible.

## What's new in 0.5.18

Nothing looks or works differently in this release; Merlin does less work to show the same thing.

* **Tab switching uses far less power.** The sidebar and top tabs redraw only the tabs that changed, not every tab, each time the window updates. With 100 tabs open, switching once a second used about 85% less energy in Merlin's main process, and the tab list finished updating after a switch in about 15 ms instead of about 100 ms.
* **Each browser update is read once.** Every window, and every request waiting for an answer, used to read every update from the browser on its own; one reader now hands each update to all of them.
* **Quieter background work.** Chromium's stack sampling profiler, which only feeds usage statistics that Merlin never sends, no longer runs. Pages whose text changes often, such as a ticking clock, no longer wake the ad blocker's page helper when it has nothing to check. A new profile no longer downloads the voices for Chromium's reading mode (about 23 MB), which Merlin doesn't have.

## What's new in 0.5.17

* **Spaces.** Keep different sets of tabs in separate spaces, each with its own name, icon and colour. The sidebar shows one space at a time, with its name above its tabs. Favourites appear in every space. Switch spaces with the buttons along the bottom of the sidebar, the space menu in the top bar, or `:space next`, `:space prev` and `:space go 2`. Right-click a tab to move it to another space.
* **Swipe between spaces.** Swipe sideways with two fingers over the sidebar or the top tabs to go to the next or previous space. Swipe past the last space to create a new one.
* **Workspaces are now saved spaces.** `:space save`, `:space open` and `gw` work as `:workspace` did, and `:workspace` still works. A saved space now opens as a new space in the current window instead of a new window. Favourites are not saved with a space, because they appear in every space. After updating, a window is no longer tied to the workspace it had open; reopen it with `:space open <name>`.
* **Sidebar sizing from Dia.** The sidebar is 190 points wide by default, with taller tab rows, tighter edges and smaller favourite tiles. If you have resized the sidebar, Merlin keeps your width; double-click its edge to return to the new default.

## What's new in 0.5.16

* **Pinned tab icons stay visible.** Closing a pinned tab unloads its page and keeps the site icon in the top bar and sidebar. Click the icon to open the page again.

## What's new in 0.5.15

* **Refined top tabs.** Pinned icons are evenly spaced, and tab titles, favicons and controls share a centerline. The selected open tab has a finer edge where it meets the toolbar, and a selected pin is highlighted inside its dock.
* **Clearer titles in tight spaces.** Inactive tabs give long titles more room until a close button appears on hover or keyboard focus. As the strip gets crowded, inactive tabs switch to centered favicons while the selected tab keeps its title.

## What's new in 0.5.14

* **Smoother Automatic Picture in Picture for WebKit video.** When you switch away from a video tab, Merlin starts the handoff as soon as the new tab layout is ready. The player keeps its on-screen position and video layer until WebKit takes over the animation.

## What's new in 0.5.13

* **Automatic Picture in Picture follows what you can see.** A video playing with sound floats when its tab or browser window goes out of view. It returns inline when you can see the page again. Switching apps while Merlin is still visible keeps the video inline, as does moving focus between two visible split panes.
* **WebKit restores video as its player updates.** Automatic Picture in Picture works on both engines, and the setting is in Settings › General.

## What's new in 0.5.12

* **Links that open another app.** Merlin shows the confirmation dialog and keeps your original tab usable. Reopening Merlin from the Dock also works while a popup is closing.
* **Setup with a live browser preview.** After Night Watch, choose a familiar browser preset or customize your layout, shortcuts, appearance, search, and favorite sites. Import supported data from another browser, resume setup after quitting, or bring your choices to another Mac with a setup code.
* **Refined browser chrome.** The address dropdown joins the address field, and the tab strip and loading indicator have updated styling.

## What's new in 0.5.11

* **Clear tab titles while dragging.** When you drag a tab or split pair across the top tab strip, its solid background covers the titles underneath.

## What's new in 0.5.10

* **A calmer New Tab.** The search card sits just above the centre of the page, with the painted Ice Blue falcon peeking over its top edge. In Dark mode, a soft charcoal gradient frames the card.
* **Steady search placement.** The search field holds its position as suggestions appear, and the card fits more comfortably in narrow panes.

## What's new in 0.5.9

* **A painted falcon for Merlin.** Ice Blue is the default app icon. Settings › Appearance offers seven other colours. Saved choices for retired icons fall back to Ice Blue.
* **Refreshed browser artwork.** New Tab, the browser product marks, and the onboarding film use the new falcon.
* **A new sound for Night Watch.** A mallet cue plays during the opening film.

## What's new in 0.5.8

* **A new first launch.** Watch a short film set in a Norwegian fjord under the northern lights, then choose your appearance, tab placement and workspace colour. You can mute, skip or replay the film. Merlin skips it automatically when Reduce Motion is on.
* **An interactive keyboard tutorial.** Practise following a link hint and jumping down the page in an offline field guide. Both exercises also work with a mouse. Setup resumes where you left off, and Help › Keyboard Tutorial reopens the guide anytime.
* **Clearer installer layout.** The document labels in the disk image stay above the Finder scrollbar.

## What's new in 0.5.7

* **Downloads stays visible.** Open recent downloads from the top tab strip or sidebar even after clearing the list.

## What's new in 0.5.6

* **A new look for New Tab.** Merlin’s pixel falcon sits above the search box, and the round Go button carries the logo’s terminal prompt (`>_`).

## What's new in 0.5.5

* **Fewer interruptions.** Bookmarking, copying a link, and zooming no longer bring up floating notifications. The status line under the page shows command results and browser errors. Update availability appears in Settings › General › Updates.

## What's new in 0.5.4

* **Picture in Picture for WebKit video.** Supported videos can float when you switch tabs, including when the player disables the page’s Picture in Picture control. Right-click or Control-click a video to enter or exit Picture in Picture, even over custom player controls.
* **Quieter tab closing.** The notification that appeared after closing a tab has been removed.

## What's new in 0.5.3

* **Neutral Dark mode.** The window, sidebar, Settings and new tab page now use charcoal gray. The workspace colour still appears on highlights and controls.
* **Ten workspace colours.** Graphite, Gold, Teal, Indigo, Lavender, Rose and Ruby join Sage, Ocean and Ember under Settings › Appearance. Choose Graphite for gray accents.

## What's new in 0.5.2

* **Wider tabs on top.** Standard tabs now reach 173 points when there’s room, giving page titles more space.

## What's new in 0.5.1

* **Keep pinned tabs available.** ⌘W closes the page and keeps its pin and the browser window open. Click the pin to reload the page.
* **A steady New Tab button.** The sidebar shows one New Tab button and keeps it visible when the tab list fills.
* **Updated Dock icon.** Merlin’s default icon matches the size of other macOS Dock icons more closely.

## What's new in 0.5.0

* **Keep video in view.** WebKit tabs can now enter picture-in-picture
  automatically when you switch away, like Chromium tabs. The sidebar
  media player lets you play, pause and skip when the site supports it.
  Tabs show when media is paused or muted.
* **Organize tabs and favourites by dragging.** Drop tabs together to
  group them, and organize favourites into folders. Folders and tab groups
  show how many unread tabs they contain. Tabs can also be renamed and
  given a custom icon from their menu.
* **More room for top tabs.** The tab strip scrolls when tabs reach their
  minimum width and holds their widths while you close tabs in succession.
* **Clearer browser feedback.** Merlin shows page zoom changes, draws its
  own back and forward swipe indicator, and displays site sign-in prompts
  and page dialogs in the browser shell. Closing a tab offers to reopen it.
* **Easier to find settings and history.** Search Settings to find a
  preference, and see repeat visits to the same page together in History.
* **A new app icon.** The pixel falcon is Merlin's default app icon and
  appears on the new tab page.

## What's new in 0.4.0

A pass over the whole interface to make it calmer and more finished, in
the spirit of Dia.

* **A cleaner sidebar.** Your Bookmarks bar folder now sits in the sidebar
  under your pinned tabs (fold it with its heading, or turn it off in
  Settings › Appearance › Bookmarks). Drag the sidebar's right edge to
  resize it; double-click the edge to reset it. A "Current tab" button
  appears when the active tab is scrolled out of sight. Double-clicking the
  empty space under your tabs opens a new one.
* **Hover cards.** Resting on a tab shows its full title and address with
  one-click actions: pin, bookmark, split, mute and copy link. A pinned tab
  that has wandered off its page shows a dot, and a way back to the page it
  was pinned on.
* **Tooltips with shortcuts** on the window's buttons, and holding (or
  right-clicking) Back or Forward lists the pages that way.
* **A quieter address field.** At rest it reads "site / page title"; with
  the pointer on it, the full address appears with bookmark and copy-link
  buttons. The star left the toolbar for the address field.
* **⌘S slides the tabs away**, and the traffic lights go with them. Move
  the pointer to the window's left edge (or top, with tabs on top) and the
  tabs float in over the page until the pointer leaves.
* **Bookmarks.** ⌘D and the bookmark button save straight into the
  Bookmarks bar, with an Edit button in the confirmation. The Bookmarks bar
  can show always, only on new tabs (the new default) or never.
* **Tabs.** New tabs can open at the top of the list (Settings ›
  Appearance › Tabs). Tabs playing sound get a mute button; sleeping tabs
  are dimmed. The tab menu gains Reload, Mute, Add to Bookmarks bar, Copy
  Link, Close Tabs Below and, for pinned tabs, Back to Pinned Page. Long
  titles fade out instead of running under the close button.
* **Fewer Chrome leftovers.** The menu bar no longer offers Chrome's Lens,
  AI Mode, Cast, vertical tabs, Name Window or Extensions items, or a
  second Enter Full Screen. The start page is called New Tab everywhere,
  never chrome://newtab.
* Pinning the first or only tab now shows at once; before, the tabs kept
  showing it unpinned until something else changed.

Known issue: after the pointer leaves the address field upwards or out of
the window, its copy-link button can stay hidden until the next click.

## What's new in 0.3.3

* **Typing in the new-tab pop-up no longer flickers.** The suggestions
  under the new-tab pop-up, the start page and the address field used to
  grey out and lose their highlight for a moment on every key. They now
  stay put until the new ones arrive.
* **No more green shade behind pop-ups.** The command bar (`:` and ⌘K),
  the new-tab pop-up and ⌘L in the centre no longer darken the window
  with a green tint; a click outside them still closes them. Settings and
  the Library dim it in neutral grey. In dark mode, those pop-ups stay
  readable over white pages.
* **Clear in the downloads panel works.** It removed only the ten most
  recent downloads, so with a longer history the next ten took their place
  and nothing seemed to happen. It now clears every finished download.
* **Escape closes Settings and the Library**, however they were opened,
  and the keyboard goes back to the page afterwards. Escape in the address
  field or the start page's search box also closes an open popover first.
* **About shows Merlin's version.** Settings › About showed Chromium's
  version and "Mac OS X"; it now shows Merlin's version, the Chromium
  engine on its own line, and macOS.
* The Merlin menu no longer says "Nothing matches" twice.

## What's new in 0.3.2

* **One profile warning, not five.** If part of your profile can't be
  opened at launch, Merlin now says "Something went wrong when opening
  your profile" once. It used to ask once for every database it couldn't
  open, about five times in a row, and could open an extra empty window
  behind the dialogs.

## What's new in 0.3.1

This release fixes what two audits of 0.3.0 found. Most of it is about
Merlin doing what it says: the address, lock and site panel tell the truth,
private WebKit browsing ends when it should, and buttons that did nothing
now work.

**Updating from 0.3.0:** releases are now signed with one Merlin
certificate instead of a fresh ad-hoc signature each time. This update
changes the signature once: macOS asks once more before Merlin can read its
saved passwords, and camera and microphone access are asked for again.
Later updates keep both.

### Fixes

* **The downloads panel's buttons work.** Every button on a download
  (pause, resume, retry, show in Finder and the rest) failed with "Unknown
  download action".
* **The address and lock are Chromium's.** The address field shows an
  address the way Chrome does (no user name or password, look-alike
  hosts in punycode), and the lock comes from the page's real security
  state, not from whether the address starts with `https`.
* **The site panel tells the truth.** It no longer says ads are blocked
  while blocking is off or its rules are still loading, and its toggle
  acts on the page it describes, even if you switched tabs meanwhile.
* **Workspaces save everything.** Making, renaming or collapsing a tab
  group, pinning a tab, changing a split and moving the window are now
  saved, and so is the last change before you close a window.
* **Editing in your editor (`ge`) keeps your text** if the window closes
  while the editor is open, and Merlin reads a save only once the editor
  has finished writing it.
* **Failures are reported.** Exporting bookmarks says Saved only when the
  file was written, and the Library shows "Couldn't load" with Try Again
  instead of an empty list when History, Bookmarks or Downloads fail.
* **Restore tabs after a crash.** If Merlin quits unexpectedly, the next
  launch asks whether to restore your tabs instead of opening an empty
  window.
* **Pages are released after `alert()`, `confirm()` and `prompt()`.** A
  page stayed stuck after you answered one of its dialogs.
* **Keys act on the page you see.** Link hints, marks (`m`) and the
  address field's Enter no longer act on another tab or an older list of
  suggestions when the answer arrives late, and two settings changed at
  once no longer undo each other in `config.toml`. The Config File editor
  refuses to save over changes made since you opened it.

### WebKit pages (Netflix and other streaming sites)

* **Private WebKit browsing ends with the last private window.** A new
  private window used to share the earlier ones' WebKit cookies and
  sign-ins.
* **WebKit pages' icons are fetched privately**, without cookies, and in
  memory only for private windows.
* **Clearing browsing data clears WebKit too**, and the private start
  page no longer claims that nothing at all is kept.
* **Bookmarks, workspaces, `browserctl` and `:yank` use the page WebKit
  shows**, not the page before it.
* **Tabs move between engines as you'd expect.** Opening an address from
  the address field, a bookmark or `browserctl` takes the tab to the right
  engine, changing a site's engine moves all its tabs, and sign-in
  pop-ups keep their link to the page that opened them.

### Interface

* **A window's interface can recover.** If it hits an error, the window
  says so and offers **Reload Interface** and **Copy Diagnostics**, and a
  failure of the interface's engine reloads every window, tabs intact,
  instead of crashing Merlin.
* **Manage bookmarks from the keyboard and VoiceOver.** Option-Up and
  Option-Down move a bookmark, Command-Delete removes it, and VoiceOver's
  Actions menu offers Move Up, Move Down, Edit and Delete. A row's buttons
  also appear when it has keyboard focus.
* **Allow browserctl** in **Settings > General** turns `browserctl` off or
  on without editing `config.toml`.
* **Finder shows Merlin's version** in Get Info, instead of Chromium's.
* **Less work while idle.** The toolbar no longer checks the page's
  colour every 1.2 seconds, only when the page may have changed, so
  Merlin wakes the Mac less and uses less CPU while you aren't using it.
* Control-Tab loads previews only for the cards it shows.
* A disabled slider can no longer be moved with the keys or VoiceOver,
  and says it is disabled.
* `:read` and `:script` are gone from the commands: they only ever
  printed an error.

### Install and release

* Releases use the hardened runtime and one signing certificate (see
  above). The disk image includes the notices for every component.
* `brew upgrade` quits Merlin before replacing it, and
  `brew uninstall --zap --cask merlin` also removes Merlin's data.

## What's new since 0.2.0

* **Fixed: dragging a tab onto the page opened a new window.** Dragging a
  tab from the top of the window onto the page always gave it a window of
  its own, instead of a split view. Now, as in Ardia, the page shows two
  drop zones, **Add left split** and **Add right split**, by its edges;
  they light up as the tab reaches them, and letting go there shows the
  tab on that side. Dragging the tab you are looking at splits it with the
  tab you used before it. Let go anywhere else on the page, or outside the
  window, for a new window; the card under the pointer shows which will
  happen.
* **Split views stay together in the tabs.** A split view's two tabs now
  show as one piece along the top (a split symbol, both titles and a line
  between them, on a soft background) and side by side on one background
  in the sidebar, so it's easy to see which tabs are split together. Drag
  the piece to move the split as a whole; pull one side down onto the page
  to take it out. A split tab's right-click menu has **Separate Split View**.
* **Turn modal keys on or off in Settings.** **Settings > Keys > Modal
  browsing** switches the keyboard layer off, so every key goes to the page
  as in any other browser. ⌘K, the menus and the mouse still reach
  everything. It writes `modal_browsing` in `config.toml`, so the file and
  the switch always agree. In 0.2.0 this needed an edit to the file.
* **No Profiles button.** Merlin has one profile. The toolbar's Profiles
  button could create more, but the rest of Merlin (workspaces, browserctl,
  the config file) only knows the one. Use workspaces and private windows to
  keep browsing apart.

## Install

Install with [Homebrew](https://brew.sh):

```bash
brew install --cask kylianmarceau/tap/merlin
```

After the first launch attempt, approve Merlin in **System Settings >
Privacy & Security > Open Anyway**. To update, quit Merlin, then run:

```bash
brew update
brew upgrade --cask kylianmarceau/tap/merlin
```

The [Merlin tap](https://github.com/kylianmarceau/homebrew-tap) tracks stable
releases and checks hourly for updates. GitHub schedules can be delayed.
Your browser profile and settings are kept.

For a direct download:

1. Download `Merlin-<version>-arm64.dmg` below. To check the download,
   compare `shasum -a 256 ~/Downloads/Merlin-*.dmg` with the `.sha256` file.
2. Open the disk image and drag **Merlin** into **Applications**.
3. Open Merlin. macOS will say it can't check the app for malicious
   software: Merlin is not notarized by Apple.
4. Open **System Settings > Privacy & Security**, find the message about
   Merlin and click **Open Anyway**, then confirm **Open**. You only do
   this once per download.

To update a direct download, quit Merlin and replace the app in Applications.
Your bookmarks, passwords, history, workspaces and `config.toml` are kept. Merlin doesn't
update itself: **Watch > Custom > Releases** on this repository to hear
about new versions, including Chromium security updates.

## What's new since 0.2.0-beta.18

* **Videos float when you switch tabs.** A video playing with sound moves
  to a picture-in-picture window when you leave its tab, and goes back
  into the page when you return. Paused or muted videos stay put, and a
  window you floated yourself is never replaced. Turn it off in
  **Settings > General > Float videos when you switch tabs**.
* **Rounded picture-in-picture windows.** The floating video window now
  has rounded corners and a matching shadow, like Safari's.
* **Peek at a link.** `gf` labels the links on the page and opens the one
  you pick in a card floating over it; `:peek <address>` does the same for
  an address. Esc or switching tabs closes it, and **Open in Tab**
  (Command-Return) keeps the page as a tab next to the current one.
* **Tab groups you can see.** Groups, including those restored from a
  workspace, now show in the sidebar (a header with the group's colour and
  name, and a coloured line beside its tabs) and along the top (a label
  and a tint behind its tabs). Click a group to collapse it; right-click
  it to rename, recolour, ungroup or close it. A tab's menu adds it to a
  new or existing group or removes it. From the keyboard, `:group name`
  groups the current tab and `:ungroup` takes it out. `browserctl tabs`
  lists each tab's group.

## What's new since 0.2.0-beta.17

* **A new tab page that matches the icon.** The painted mound above the
  search box is replaced by the app icon's globe and wing, in the same
  thick paint and your workspace colour. The globe peeks over the top of
  the search box, with the wing arched over it to the falcon.

## What's new since 0.2.0-beta.16

* **Choosing Daylight works.** Picking the Daylight app icon in Settings
  showed Merlin's old flat falcon in the Dock. It now shows Daylight, while
  Merlin runs and after you quit.
* **The app icons use the original painting.** All nine colour themes are
  now drawn from the first Wrapped painting. Midnight is that original,
  so the separate Original choice is gone; if you had picked it, Merlin
  shows Midnight. Daylight, the default, is now on a white ground.

## What's new since 0.2.0-beta.15

* **A new, painted app icon.** Merlin's icon is now a falcon's wing of
  thick paint wrapped round a gilded globe, on a cream ground (Daylight).
* **Choose your app icon.** Settings › Appearance › App Icon offers ten
  colour themes: Daylight, Midnight, Original, Cobalt, Ember, Ocean,
  Aurora, Gilt, Forest and Blush. The Dock and the app switcher change at
  once, and the Dock keeps your choice after you quit Merlin. With macOS's
  Tinted or Clear icon style, Merlin shows its standard icon so macOS can
  restyle it.

## What's new since 0.2.0-beta.14

* **Drag downloads out.** Drag a finished file from the downloads panel
  or the Library to the desktop, a Finder window, Mail or a page's upload
  field, just as you would from Finder. Clicking it still opens it.
* **A loading bar instead of a spinner.** While a page loads, a thin bar
  runs along the bottom of the address field: quickly at first, then
  creeping on until the page is ready, then it fills and fades. Tabs no
  longer show a spinner. A tab that loads in the background gently pulses
  its icon.
* **Clearer download starts.** When a download starts, the file's icon
  lifts off the page and flies into the Downloads button, which nudges as
  it lands. While files arrive, a ring around the button fills with their
  progress (it circles until the size is known), with a count when several
  are downloading. With Reduce Motion the icon only fades.
* **Drag tabs into split view or a new window.** Drag a tab from the tabs
  onto the left or right half of the page to show it beside the current
  tab in a split view; the half it will take lights up. Drag a tab out of
  the window to give it a window of its own, under the pointer. In the
  sidebar you can now also drag tabs up and down to reorder them. A tab's
  right-click menu has **Open in Split View** and **Move to New Window**.

## What's new since 0.2.0-beta.13

* **Glass or Classic.** Settings › Appearance › Interface style. On
  macOS 26 or later, **Glass** draws popovers, menus and pop-ups in Apple's
  Liquid Glass. **Transparency** goes from nearly solid, through frosted
  (the default), to clear glass. You can tint the glass with your workspace
  colour and choose how strongly. **Classic** keeps everything solid.
  Toolbar buttons and the address bar look the same in both.
* **A new downloads panel.** Smaller and quieter: each file has its
  Finder icon, one line with its size, and a thin progress bar while it
  downloads. Show in Finder appears when you point at a file. Open folder,
  Remove and Retry are in its right-click menu, and **Clear** empties the
  list. With tabs on top, the Downloads button now sits at the far right,
  so the panel opens at the edge of the window rather than over the
  middle of the page.
* **New settings in General.** Make Merlin your default browser, open it
  at login, and ask before quitting with ⌘Q or before closing a window
  with several tabs. Choose whether typed text that looks like a website
  opens it or searches. Export your bookmarks to an HTML file.
* **Update checks, off by default.** Settings › General › Updates can ask
  GitHub Releases for a newer version when you click **Check Now**, or
  every eight hours. Choose the Stable or Beta channel. Merlin never
  downloads or installs anything itself.
* **New settings in Appearance.** Show the address bar in the toolbar or
  the sidebar. Choose a compact toolbar, a bookmarks bar, borderless
  windows, and a frame around the page (which can disappear in full
  screen). Set how strongly the selected tab glows, use thin scroll bars,
  and pick one of five alternate app icons (the Dock shows it while Merlin is open).
* **⌘L** opens the address in a pop-up in the middle of the window.

## What's new since 0.2.0-beta.12

* **Fixed: fullscreen video and PDFs kept the tabs and toolbar.** A
  page's fullscreen button (a YouTube video, a PDF, a game) made the whole
  window fullscreen but left the tabs, toolbar and address bar around the
  page. Now the page alone fills the screen, as in Chrome, and Esc brings
  everything back. Control-Command-F still makes the window fullscreen with
  its tabs and toolbar. Leaving fullscreen with the green button or Mission
  Control now also ends the page's fullscreen.

## What's new since 0.2.0-beta.11

* **Faster to open.** Merlin opens your existing windows about 120 ms
  sooner (460 ms from launch to the first page, against 577 ms before, on
  an M2). Chromium kept a temporary link to Merlin's program for an
  auto-updater Merlin doesn't have, and macOS then checked the whole program
  again before every launch. The window also appears as soon as it has
  drawn, without waiting for an empty frame first.
* **Faster tab switching.** Switching tabs shows the page sooner, about a
  display frame faster with few tabs open and more with many: the page's
  drawing surface is ready before you switch instead of being made during
  the switch, and the tab strip no longer rebuilds itself on every switch.
* Nothing looks or works differently.

## What's new since 0.2.0-beta.10

* **Fixed: Control-Tab did nothing on a Netflix tab.** While a WebKit page
  (Netflix and the other streaming sites) had the keys, Control-Tab and
  Control-Shift-Tab went to the page, and Netflix's player kept them. The
  browser's own tab, window and quit shortcuts now always reach Merlin
  first, as they do on Chromium pages.

## What's new since 0.2.0-beta.9

* **Fixed: Netflix went black after switching tabs.** Coming back to a
  Netflix tab showed a black picture while the sound played on. The video
  now stays on screen.

## What's new since 0.2.0-beta.8

* **Netflix plays.** Netflix, Disney+, Max, Prime Video, Hulu, Apple TV,
  Spotify's web player and similar services now open in WebKit, Safari's
  engine, inside the same tab, and their video plays. The tab looks and
  behaves like any other; Back from the site's first page returns to where
  you were. WebKit keeps its own sign-ins, so sign in to these services
  once more. Turn this off in **Settings > General > Protected video**, or
  right-click any tab to open its site in the other engine.
* **Widevine is gone.** It never got Netflix to play in Merlin's Chromium,
  so Merlin no longer downloads it. H.264 and AAC video still play.

## What's new since 0.2.0-beta.7

* **Fixed: Enter on the start page answers at once.** After typing an
  address or search on the start page and pressing Enter, the start page
  stayed on screen until the site had drawn, so it looked as if nothing
  had happened. It now clears straight away while the page loads.

## What's new since 0.2.0-beta.6

* **Fixed: you can see the cursor in text fields in Light mode.** With
  Merlin set to Light on a Mac in dark mode, the blinking cursor in the
  address bar, start page, pop-ups and find bar was drawn white on white.
  It is now black in Light mode and white in Dark mode.

## What's new since 0.2.0-beta.5

* **Fixed: Enter opens the highlighted suggestion.** On the start page and
  in the new-tab pop-up, typing `youtu` and pressing Enter searched Google
  for "youtu" even though YouTube was highlighted. Enter now opens the
  highlighted suggestion, and the first press of the down arrow moves to
  the next one.

## What's new since 0.2.0-beta.4

* **The toolbar matches the page.** With tabs on top, the active tab and
  toolbar take the colour the site draws along its top edge, so they run
  straight on into the page: YouTube's dark header gets a dark toolbar,
  GitHub's black one a black toolbar and a white page a white one, with
  no line between them. Text and icons turn light or dark to suit.
  Settings > Appearance > Site colour still offers the brand-colour styles
  (Soft and Vivid) and White.

## What's new since 0.2.0-beta.3

* **Fixed: pages no longer fade in.** Every page load used to stall and
  then cross-fade from black or grey into the new page. Pages now appear
  as soon as they paint, as in other browsers.
* **Start page searches** keep the start page up until the results paint,
  instead of flashing an empty page first.
* Address bar suggestions appear without an animation.

## What's new since 0.2.0-beta.2

* **Fixed: GitHub and other sites closing with "This page stopped
  working".** Pages that use web workers were ended by the browser because
  of a missing piece of the ad blocker; they now load normally.
* **Fixed: `:vsplit` and `:split`** now show both halves (one side used to
  stay blank). `:hsplit` works as another name for `:split`.
* **Ctrl+Tab walks through every recent tab again.** A tap goes to the tab
  you used last; hold `Ctrl` to see every tab as a card with a preview and
  press `Tab` to move through them. It had been stuck switching between
  two tabs.
* **New tabs as a pop-up:** `⌘T` opens the pop-up straight away, without a
  blank tab flashing open and closed behind it, and the cursor is in the
  search field, so typing and Escape work at once.
* **Pop-ups:** the command bar (`:` and `⌘K`), the new-tab pop-up and Run a
  Command are now the same size, in the middle of the window, and appear
  without a fade.
* **Start page:** its search field shows suggestions as you type, like the
  address bar.
* The toolbar and tab colours change instantly, and Merlin follows
  macOS's Reduce Motion setting.

## What's new since 0.1.0-beta.1

* **A new native interface.** The browser window, sidebar, address bar,
  pop-ups and Settings are now drawn natively (React Native for macOS)
  instead of with Chromium's own UI, in Merlin's new Tide design: one
  tinted shell over vibrancy, a white page card, glass pop-ups and
  Merlin's own icons.
* **New start page** with the workspace orb, and an option in
  Settings > Appearance to open new tabs as a search pop-up over the
  current page.
* **Tabs** join the toolbar, and switching tabs is faster.
* Escape now leaves the address bar, Find and the command bar.
* Widevine, AAC and H.264 for streaming sites (Spotify's web player and
  similar).
* Lighter: no Google field trials, Gemini, Cast or remote desktop host,
  and English only (about 47 MB smaller).
* Modal keys are optional: with them off, Cmd-K opens Merlin's menu and
  dragging a tab to the page's edge splits the window.

## What's in it

* Neovim-style modes: Normal, Insert, Visual, Command, Hint and Passthrough,
  with counts, remapping, aliases, marks and macros.
* Link hints (`f`, `F`, `yf`, `gi`) that reach into iframes and web
  components.
* One fuzzy palette for commands, URLs, tabs, history, bookmarks and
  workspaces; `?` searches every command and its keys.
* Reading tools: page outline (`gO`), heading/code/table jumps, a list of
  every link, copy the page as Markdown and Visual-mode selection. (Chromium's
  Reading mode needs its side panel, which Merlin doesn't have.)
* A tab sidebar or tabs on top, hidden tabs (`⌘S`), tab groups, pinned
  tabs and splits (`<C-w>v`, `<C-w>s`).
* `Ctrl+Tab` goes back to the tab you used last; hold `Ctrl` to see every
  open tab as a card and press `Tab` to move through them. Settings >
  General switches it to tab order.
* `⌘Q` quits at once, with no "Hold ⌘Q to Quit" panel.
* Workspaces that save themselves, restore your session after a crash and
  can be tied to a project folder.
* Edit any text field in Neovim or your own editor (`ge`).
* `browserctl` to drive the browser from your terminal or editor.
* Merlin's own start page, Settings, address card and pop-ups, in light
  and dark.

Press `?` in the browser for every key, or read the
[README](https://github.com/kylianmarceau/merlin#readme).

## Known limitations

* **Not notarized.** macOS asks for approval on first launch (see Install).
* **No automatic updates.** Replace the app by hand for each release.
* **Ad blocking is on by default and new.** If a site misbehaves, run
  `:adblock site toggle` on it, or turn protection off in Settings >
  Blocking.
* **No Google services:** no Sync, and features that need Google API keys
  don't work: Safe Browsing lookups, spell-check dictionary downloads,
  Translate and Google location.
* **Streaming sites run in WebKit.** Netflix and other DRM services open in
  WebKit, which keeps its own sign-ins and has no modal keys, link hints,
  find in page, downloads, ad blocking or Chromium history. After a
  restart such a tab comes back as the page before the site.
* **Chrome Web Store installs may be refused** or need manual steps;
  unpacked and `.crx` extensions work.
* **One profile.** Use workspaces and private windows to separate things.
* **No Reading mode.** Chromium's needs the side panel, which Merlin
  doesn't have. The outline (`gO`) and `yM` (copy as Markdown) cover some of
  it.
* **Error pages look like Chromium's.** Network errors and certificate
  warnings use Chromium's own styling.

## Reporting problems

Open an [issue](https://github.com/kylianmarceau/merlin/issues) with the
version from `chrome://version`, your macOS version and the steps to
reproduce. Report security problems privately, not in an issue: use
**Report a vulnerability** on the repository's
[Security tab](https://github.com/kylianmarceau/merlin/security) (see
[SECURITY.md](https://github.com/kylianmarceau/merlin/blob/main/SECURITY.md)).
