<div align="center">

<img src="branding/merlin-tulip.png" alt="Merlin's painted tulip" width="112">

<h1>Merlin</h1>

<p>A Chromium browser for macOS that you can drive entirely from the keyboard, with Vim keys.</p>

<p>
  <a href="https://github.com/kylianmarceau/merlin/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/kylianmarceau/merlin?label=release&color=c2410c"></a>
  <img alt="Platform" src="https://img.shields.io/badge/macOS_14+-Apple_Silicon-292524">
  <img alt="Chromium" src="https://img.shields.io/badge/Chromium-159-292524">
  <a href="LICENSE"><img alt="License" src="https://img.shields.io/badge/license-BSD--3--Clause-292524"></a>
</p>

<p>
  <a href="#install"><b>Install</b></a> ·
  <a href="#features">Features</a> ·
  <a href="#keys">Keys</a> ·
  <a href="#configuration">Configuration</a> ·
  <a href="#privacy-and-your-data">Privacy</a> ·
  <a href="#limitations">Limitations</a> ·
  <a href="#build-from-source">Build</a>
</p>

</div>

<!-- TODO: add a screenshot of a browser window here, e.g.
<p align="center"><img src="docs/images/merlin.png" alt="Merlin with link hints on a page" width="900"></p>
-->

Merlin is Chromium with a modal keyboard layer and its own native macOS
interface. You can follow links, switch tabs, split the window, search your
history and edit text fields in Neovim without touching the mouse. Sites,
extensions, passwords and DevTools work as they do in Chrome.

Typing in a text field always goes to the page, and any site can have its
own shortcuts back. If you only want a clean Chromium, switch off
**Settings › Keys › Modal browsing**: every key then goes to the page, and
everything stays a click or ⌘K away.

> [!NOTE]
> Merlin needs an Apple Silicon Mac (M1 or later) and macOS 14 Sonoma or
> later. It is ad-hoc signed and not notarized by Apple, so macOS asks you to
> approve it once (see below).

## Install

### Homebrew

```bash
brew install --cask kylianmarceau/tap/merlin
```

### Direct download

1. Download `Merlin-<version>-arm64.dmg` from the
   [latest release](https://github.com/kylianmarceau/merlin/releases/latest).
   To check it, compare `shasum -a 256 ~/Downloads/Merlin-*.dmg` with the
   release's `.sha256` file.
2. Open the disk image and drag **Merlin** into **Applications**.

### First launch

Open Merlin. macOS says it can't check the app for malicious software,
because Merlin isn't notarized by Apple. Open **System Settings › Privacy &
Security**, click **Open Anyway** next to the message about Merlin, then
**Open**. You only do this once per download, and there is no need to turn
off Gatekeeper.

On a fresh installation, Merlin plays a short film. Choose **Skip intro** to
go straight to setup, or **Use defaults** at the end of the film to start
browsing. Preview your tab layout, theme and New Tab design before saving
them. Bringing data from another browser is optional. Updating an existing
profile skips setup.

### Updating

Open **Settings › General**, click **Check Now**, then choose **Update and
Restart**. Merlin downloads the release from GitHub, verifies it and
reopens when installation finishes. Turn on **Check for updates
automatically** during setup or in General to check every eight hours while Merlin is running. When a release is available, the Merlin menu opens its update details.
Installation starts when you choose **Update and Restart**.

If you are on 0.5.31 or earlier, install one current release manually. The signing
identity changed in 0.5.32. Subsequent releases can update through Settings.

If Settings only offers **View Release**, or an update leaves Merlin unable
to update again, follow the [manual repair steps](docs/RELEASE.md#repairing-an-update).
Your bookmarks, passwords, history, saved spaces and `config.toml` are kept.

To upgrade with Homebrew:

```bash
brew update
brew upgrade --cask kylianmarceau/tap/merlin
```

**Watch › Custom › Releases** on this repository announces new versions.
Releases follow Chromium's security updates. The aim is a release
within three days of a Chromium Stable security fix, and within a day for
bugs exploited in the wild.

### Uninstalling

```bash
brew uninstall --cask merlin
```

or drag Merlin from Applications to the Bin. `brew uninstall --zap --cask
merlin` removes your data as well; otherwise, to remove it, delete:

- `~/Library/Application Support/Merlin` and `~/Library/Caches/Merlin` (the
  browser profile and its cache, with a folder for each space that keeps
  its own data)
- `~/.config/modal_browser` (configuration) and `~/.local/share/modal_browser`
  (saved spaces)
- `~/Library/Preferences/io.github.kylianmarceau.merlin.plist` (interface
  settings)
- `~/Library/WebKit/io.github.kylianmarceau.merlin` and
  `~/Library/HTTPStorages/io.github.kylianmarceau.merlin` (sign-ins for
  streaming sites)

## Features

**Modes.** Normal for moving around, Insert for typing (entered
automatically when a field is focused), Visual for selecting text, Command
for the `:` line, Hint for link labels and Passthrough to send every key to
the site. Outside Normal mode a slim line under the page shows the mode and
the keys typed so far; in Normal mode nothing is shown.

**Link hints.** `f` labels every link on the page and you type the label to
follow it. `F` opens it in a new tab, `yf` copies it, `gi` jumps to a text
field and `gf` peeks at the link in a card floating over the page (`⌘↩` keeps
it as a tab, `Esc` closes it). A peek stays with its tab: go to another tab
and it is there when you come back. Hints reach into iframes and web
components.

**One palette.** `:` and ⌘K take commands, addresses and searches. `b`
switches tabs and `?` searches every command and shows its key. Everything
is fuzzy-matched. Pause after a prefix like `g` or `<C-w>` and the line
under the page lists every key that can follow.

**Long pages.** `gO` opens an outline of headings, code blocks and tables.
`]]` and `[[` jump between headings, `]c` between code blocks and `]t`
between tables. `gl` lists every link on the page, `yM` copies the page as
Markdown and `yc` copies a code block.

**Tabs and splits.** Tabs in a sidebar or along the top. `⌘S` folds the
sidebar to a column of icons, and pointing at it slides the names out over the
page. Choose **Hide it all** in **Settings › Appearance** to have it go
altogether, as tabs along the top do. A site with its own `⌘S` gets it in
Passthrough mode (`<C-v>`).
Split the window with `<C-w>v` or `<C-w>s`, or drag a tab onto either half
of the page. Pin tabs with `gp`. Group tabs from a tab's menu or with
`:group research`; a group can be renamed, recoloured and collapsed.
Hold Control and tap Tab to preview tabs. Shift-Tab goes back, Escape
cancels, and releasing Control opens the highlighted tab. In the Rust shell,
Control-T also opens the switcher on a page in Normal mode. In **Settings
→ General → Tabs and links**, choose recent tabs or tab order. **Control-Tab
timing** lets you switch on Control release (the default), on each Tab
release, or immediately on each press. The preview shows every open tab, five
to a row; **Control-Tab layout** puts them one under the other instead.

**Spaces.** A window keeps its tabs in spaces, as Arc and Zen do: each
has a name, an icon and its own colour, and the sidebar shows one at a time,
with the favourites in every space. Swipe sideways with two fingers over the
sidebar or the tabs along the top to go to the next space, or past the last
one to make a new one. The buttons along the sidebar's foot pick a space;
`:space next`, `:space prev`, `:space go 2` and `:space new Work` do it from
the keyboard, and right-clicking a tab moves it to another space. A space
can be saved to a file with `:space save research` and opened later with
`gw` in any window: its tabs, splits and groups come back. Saved spaces keep
up to date as you go, and your last session comes back on launch, even
after a crash. A saved space can be tied to a project folder and opened from
that folder's terminal with `merlin space here`.

**A space's own data.** A space can keep its own data, as Arc's spaces can:
its own logins and cookies, history, passwords, bookmarks, extensions and
favourites, so you can be signed in to your work accounts in Work and your
own in Personal, side by side in one window. Choose **New Space with Its Own
Data** from a space's menu or the space menu in the top bar, or turn on
**Keep its own data** (Tab) when you name a new space. A new space otherwise
shares the data of the space showing, and any number of spaces can share
data; a space's menu says which others share its data. Settings are the
same in every space. Going to a space with other data shows that space's
own window in the same place, so its pages don't slide in with a swipe, and
in full screen the window enters full screen again. Moving a tab to a space
with other data opens its page again there, signed in as that space is.
**Close Space** or `:space close` closes its tabs and keeps its data. Choose
**Reopen Closed Space** from a space’s menu, or use `:space go` with its
name. **Delete Space…** asks for confirmation before removing the last
space using dedicated data. Closed spaces still count as owners. If cleanup
is interrupted, use **Finish Deleting Space…** from its menu. Home keeps
its data. Saved spaces open with the data of the window you open them in.

**Coming from Arc.** **Settings › General › Bring your spaces from Arc**
shows the spaces Arc left on your Mac. The ones you choose arrive with their
names, icons, colours, folders and tabs, and the tabs load when you open them.
Folders become closed tab groups, or bookmarks if you prefer. The first run
offers it too.

**Links from other apps.** In **Settings › General**, choose where they open
by the app that sent them or the site they go to: a new tab, a compact window
or one of your spaces. **Try a link** says which rule it would follow.

**Edit in your editor.** Press `ge` to pick a field, or `Ctrl+Shift+E` while
typing, and the text opens in Neovim or any editor you configure. Saving
writes it back to the page. Password and payment fields are never sent out.

**Ad blocking.** On by default, using Brave's Rust filter engine natively,
not as an extension: network requests, cosmetic filters, scriptlets and
pop-ups. Choose lists and turn it off in **Settings › Blocking**, or for one
site with `:adblock site toggle`. Your own rules go there too, in uBlock
Origin's format, each with a line that says what it does, and you can add any
list by its address.

**Hide anything on a page.** Press `gz` and type the letter on a part of the
page, or click it, and the site stays without it. `↑` picks a larger part and
`↓` a smaller one. Right-click also has **Hide This**. The site button in the
address field counts what you hid, and puts it back.

**Page controls.** With tabs on top, the button at the end of the address
field opens one panel for the page: share, find, zoom, mute, your extensions,
ad blocking, the engine, permissions, hidden parts and the Space its links
open in. "…" has printing, saving, passwords and forgetting the site.

**Extensions within reach.** Pin the ones you use from the page controls, or
from the sidebar's Extensions button: their icons stay beside it, open with one
click, and can be dragged into order.

**Video.** H.264 and AAC play in Chromium. Netflix, Disney+, Prime Video,
Spotify's web player and other DRM services open in WebKit (Safari's engine)
inside the same tab, where they play. A video playing with sound floats in a
picture-in-picture window when you switch tabs and goes back when you
return. To float a video yourself in a WebKit tab, right-click or Control-click
the video and choose **Enter Picture in Picture**.

**Marks and macros.** `ma` sets a mark and `'a` returns to it. `qa` … `q`
records a macro and `@a` replays it. Counts work too, as in `5j`.

**Scripting.** `merlin` controls the running browser from a terminal,
Neovim or a script. See [Merlin CLI](#merlin-cli).

**Tab activity.** Right-click a background tab and choose **Sleep This Tab** to
free its page until you return. **Keep Tab Awake** exempts a tab from automatic
sleep. In **Settings › Performance**, **Refresh** shows how many tabs in the
current view are sleeping and when the count was taken.

**New tabs.** Echo is the default. Choose Echo, Keycap, Merlin 98 or Signal
in **Settings › Appearance › New Tab design**. Each design has its own search
suggestions list. Echo's opens inside its search bar and works like the address
bar's: the rest of an address fills in as you type, and Return or Tab takes it.
In Keycap, press ⌥ and the number on a result to open it.
The page and its tulip take the colours of the Space you are in; private
windows stay grey. The palette button at the lower right opens the Space's
colours.
Turn on **Quiet New Tab** to reduce motion. If ⌘T opens a search over the
current page, turn off **Open new tabs as a pop-up** to see the full design.

**Space colours.** Choose the palette button on a new tab, or right-click a
Space and choose **Colour**, then its **colours…** item. Mix one to three
colours on the wheel, or pick one of twelve blends or nine single colours.
**Strength** makes them richer, the slider under it adds texture, and the
dial turns the direction they run in. Changes show at once; ⌘Z or **Undo**
takes them back.

**Looks.** **Settings › Appearance** offers the same Space colours, Glass (Liquid Glass, on macOS 26) or Classic surfaces (macOS 14 and 15 always draw
Classic panels, over a translucent window), the address bar in the sidebar or the
toolbar, toolbars that take the site's colour, a bookmarks bar, a frame
around the page, and seventeen painted tulip app icons. Paper, a black tulip on
white, is the default, and turns white on black when macOS shows dark icons.
Dark mode uses neutral charcoal surfaces. Merlin follows macOS's light and
dark mode and Reduce Motion.

## Keys

Press `?` in the browser for the full, searchable list. `Esc` returns to
Normal mode (`Shift+Esc` in Passthrough).

| Key | Action | Key | Action |
|---|---|---|---|
| `j` `k` `h` `l` | Scroll | `gg` / `G` | Top / bottom |
| `<C-d>` / `<C-u>` | Half page down / up | `H` / `L` | Back / forward |
| `f` / `F` | Follow link / in new tab | `gi` | Focus a text field |
| `o` / `O` | Open URL or search / in new tab | `t` | New tab |
| `J` / `K` | Next / previous tab | `b` | Switch tab |
| `d` / `u` | Close tab / reopen | `r` / `R` | Reload / hard reload |
| `/` then `n` `N` | Find in page | `yy` | Copy URL |
| `gO` | Page outline | `gl` | Links on the page |
| `<C-w>v` / `<C-w>s` | Split side by side / stacked | `<C-w>o` | Close split |
| `gw` | Spaces | `ge` | Edit field in your editor |
| `:` or `⌘K` | Command line | `?` | Search commands and keys |

<details>
<summary><b>More keys</b></summary>
<br>

| Key | Action | Key | Action |
|---|---|---|---|
| `<C-f>` / `<C-b>` | Page down / up | `gu` / `gU` | Up one level / site root |
| `ym` | Copy Markdown link | `yf` | Copy a link |
| `yc` | Copy a code block | `yM` | Copy page as Markdown |
| `p` / `P` | Open URL from clipboard / in new tab | `gp` | Pin tab |
| `]]` / `[[` | Next / previous heading | `]c` / `[c` | Next / previous code block |
| `]t` / `[t` | Next / previous table | `<C-w>w` / `<C-w>x` | Next split / swap splits |
| `gf` | Peek at a link | `gz` | Hide part of a page |
| `:hide undo` | Put back what you hid last | `:group` / `:ungroup` | Group tab / take it out |
| `gh` / `gb` | Search history / bookmarks | `v` | Visual mode |
| `ma` / `'a` | Set / go to mark | `qa` … `q`, `@a` | Record / play macro |
| `i` | Insert mode | `<C-v>` | Passthrough mode |
| `M` | Merlin menu | `⌘S` | Fold / open the sidebar, or hide / show top tabs |

</details>

## Configuration

Merlin reads `~/.config/modal_browser/config.toml` (or
`$XDG_CONFIG_HOME/modal_browser/config.toml`). Every setting is optional;
**Settings › Config File** opens and saves it. Run `:config-reload` to apply
changes without restarting. Errors are reported with their line number, and
the rest of the file still loads.

```toml
[options]
modal_browsing = true         # false: every key goes to the page
hint_chars = "sadfjklewcmpgh"
smooth_scroll = true
passthrough_sites = ["mail.google.com", "*.figma.com"]

# Edit fields with Neovim in Ghostty
editor = ["/Applications/Ghostty.app/Contents/MacOS/ghostty",
          "--quit-after-last-window-closed=true", "-e", "nvim", "{file}"]

[keys.normal]
"<C-n>" = "tabnext"
",g" = "open https://github.com"

[aliases]
notes = "space open notes"

[unmap]
normal = ["d"]                # give this key back to sites
```

<details>
<summary><b>Every option</b></summary>
<br>

| Option | Default | What it does |
|---|---|---|
| `modal_browsing` | `true` | Modes, hints and key bindings. `false` sends every key to the page; Settings › Keys › Modal browsing writes this |
| `scroll_step` | `60` | Pixels per `j`/`k`/`h`/`l` step |
| `smooth_scroll` | `true` | Animate page-sized jumps (`gg`, `G`, `<C-d>`, `<C-f>`) |
| `sequence_timeout_ms` | `1000` | How long a prefix like `g` waits for the next key |
| `hint_chars` | `"sadfjklewcmpgh"` | Characters for hint labels, easiest first |
| `auto_insert` | `true` | Enter Insert mode when a text field gets focus |
| `vertical_tabs` | `true` | Tabs in a sidebar by default; a layout you pick in the window wins |
| `hide_tabs` | `false` | Start with the tabs hidden |
| `passthrough_exit` | `"<S-Esc>"` | The key that leaves Passthrough (plain `Esc` goes to the site) |
| `passthrough_sites` | `[]` | Sites that start in Passthrough; `"*.example.com"` also matches `example.com` |
| `restore_session` | `true` | Reopen last session's windows at launch; Settings › General › On startup wins |
| `workspace_autosave` | `true` | Keep a saved space's file up to date as its tabs change (`space_autosave` also works) |
| `browserctl` | `true` | Accept commands from `merlin` over a socket only you can reach |
| `editor` | `$VISUAL`, then `$EDITOR` | The program `:edit` runs, as a list; `"{file}"` is the temporary file |
| `edit_key` | `"<C-S-e>"` | While typing, opens the field in your editor |

Tables: `[keys.normal]` and `[keys.visual]` map keys in Vim notation (`<C-x>`
Control, `<D-x>` Command, `<A-x>` Option, `<S-x>` Shift) to command lines.
`[aliases]` defines your own commands, which appear in completion and under
`?`. `[unmap]` gives keys back to sites. Appearance is in Settings, not in
this file. [docs/config.example.toml](docs/config.example.toml) is a
commented example of everything.

</details>

## Merlin CLI

`merlin` talks to the running browser over a Unix socket that only your
user can open. There is no network listener, and private windows are not
visible to it.

Follow the [CLI installation steps](docs/RELEASE.md#install-the-cli) to
add `merlin` to `~/.local/bin`.
To build and install from a clone with Rust, run:

```bash
git clone https://github.com/kylianmarceau/merlin.git
cd merlin
scripts/install_merlin_cli.sh                # installs to ~/.local/bin
```

```bash
merlin open https://docs.rs                # open in a new tab
merlin open --current rust lifetimes       # search in the current tab
merlin tabs --json                         # list tabs, with their groups
merlin focus --tab 3
merlin selection                           # print the selected text
merlin space here                          # open this folder's saved space
merlin command 'vsplit https://docs.rs'    # run any : command
```

Turn it off in **Settings › General › Allow command-line access** or set
`browserctl = false` in the config.

## Privacy and your data

Merlin has no telemetry, crash reporting, accounts or AI features. On top of
Chromium it adds two kinds of network request, both over HTTPS with no
browsing data attached:

- **Filter lists** for the ad blocker, from EasyList and GitHub, and from the
  address of any list you add. Turn off automatic updates in **Settings ›
  Blocking**.
- **Update checks** to GitHub Releases, only if you turn them on in
  **Settings › General › Updates**.

Gemini, Lens, Help me write, Cast and Google's field trials are off, and
Merlin has no Google API keys, so nothing goes to Google Sync or Safe
Browsing either (see [Limitations](#limitations)). Chromium's own requests,
such as extension updates from the Chrome Web Store, work as in Chromium.

[docs/PRIVACY.md](docs/PRIVACY.md) lists every file, socket and piece of
page data Merlin touches. Everything else stays on your Mac: the Chromium
profile in
`~/Library/Application Support/Merlin` (and beside it, the data of each
space that keeps its own), `config.toml`, workspaces (`0600`
JSON files), interface settings in macOS's defaults and WebKit's separate
site data for streaming services. Text you send to your editor goes through
a private temporary file, deleted when the edit ends (it is kept, and its
path shown, only if writing it back fails).

## Limitations

Merlin is Chromium underneath, so rendering, the sandbox, site isolation,
passwords, autofill, PDFs, DevTools and extensions behave as in Chrome.
These are the differences; [docs/CAPABILITIES.md](docs/CAPABILITIES.md) has
them all in one table, with how each is tested:

- **No Safe Browsing.** Chromium's phishing and malware lookups need Google
  API keys that Merlin doesn't have. Other security warnings, such as for
  certificates, still work.
- **No Google Sync, Translate or spell-check downloads**, for the same
  reason. Bookmarks and passwords stay on your Mac.
- **Streaming sites run in WebKit.** Merlin's Chromium has no Widevine.
  WebKit tabs keep their own sign-ins and have no modal keys, link hints,
  find in page, downloads, ad blocking or Chromium history; commands that
  need them say "Not available in WebKit tabs". Bookmarks, workspaces,
  `merlin` and session restore keep the WebKit page itself, and Clear
  browsing data clears both engines. A site's sign-in pop-ups open in their
  own window. Right-click a tab to move a site between engines (every tab on
  it moves), or turn this off in **Settings › General › Protected video**. For a WebKit download, open its site menu and choose **Retry Download in Chromium** when available. If the download requires a sign-in, reopen its site in Chromium and sign in there.
- **No profiles.** Spaces with their own data and private windows keep
  browsing apart; there's no profile picker, guest mode or Chrome sign-in.
- **No Reading mode or side panels.** Extensions that use a side panel or
  `chrome.action.openPopup()` don't get them.
- **Chrome Web Store installs may need extra steps.** Unpacked and `.crx`
  extensions work.
- **Error pages look like Chromium's.** Network errors and certificate
  warnings use Chromium's own styling, in Merlin's name.
- **Apple Silicon only.** No Intel, Windows or Linux builds.

## Build from source

This repository holds only Merlin's code: the Chromium overlay (`overlay/`),
small patches to Chromium (`patches/`) and the interface, a Rust and GPUI
shell (`shell/`). The build links the overlay into a Chromium
checkout at the version pinned in [`UPSTREAM_PIN`](UPSTREAM_PIN), builds the
engine and the interface separately, then assembles them into one app.

**Requirements:** an Apple Silicon Mac, full Xcode, about 100 GB of free
disk space and 16 GB of RAM, Python 3, Rust and Xcode's Metal toolchain
(`xcodebuild -downloadComponent MetalToolchain`). The first Chromium
checkout and build take several hours.

```bash
# Chromium's tools
git clone https://chromium.googlesource.com/chromium/tools/depot_tools.git ~/depot_tools
export PATH="$PATH:$HOME/depot_tools"

# Merlin
git clone https://github.com/kylianmarceau/merlin.git
cd merlin

# Check the machine, then fetch Chromium at the pinned version
scripts/bootstrap_chromium.sh
scripts/bootstrap_chromium.sh --fetch

# Link Merlin into the checkout, apply the patches, add the blocker's data
scripts/apply_overlay.sh
~/chromium/src/third_party/cpython3/host/bin/python3 scripts/prepare_adblock_deps.py --src ~/chromium/src
python3 scripts/prepare_adblock_resources.py

# Build the engine (optimized, PGO) and the interface
scripts/build_release.sh
scripts/build_gpui_shell.sh

# Assemble them into one app
python3 scripts/assemble_app.py \
  --engine-app ~/chromium/src/out/Release/Merlin.app \
  --shell-app shell/target/release/MerlinShell.app \
  --output shell/target/assembled/Merlin.app
open shell/target/assembled/Merlin.app
```

Chromium is checked out to `~/chromium` by default; set `CHROMIUM_DIR` for
another path (without spaces). The engine on its own (`out/Release/Merlin.app`)
opens Chromium's windows without Merlin's interface or keys, so always run
the assembled app. Each build script stamps its product with the commit it
was built from and its binary's UUID (`scripts/stamp_build.py`). Assembly
refuses a product built from other sources, or rebuilt without its build
script, and an output that already exists. It records both products' commits,
the lockfiles' hashes and every binary's UUID, which the end-to-end tests
(`scripts/run_e2e_tests.sh`) and packaging check. Packaging a release is covered in
[docs/RELEASE.md](docs/RELEASE.md), and the interface's architecture in
[shell/README.md](shell/README.md).

### Development

```bash
(cd shell && cargo test)       # the interface's state, protocol, components and design rules
scripts/check.sh               # formatting, lints, Rust and C++ tests, patch checks
scripts/run_browser_tests.sh   # ad-blocker tests inside Chromium (needs a build)
scripts/run_e2e_tests.sh       # end-to-end tests against the assembled app
scripts/check_upstream.py      # is there a newer Chromium security release?
cargo run -p modalctl          # try the modal core in a terminal, no Chromium needed
```

The Rust core (modes, keymaps, commands, config, hints, workspaces) and the
interface's checks build and test without a Chromium checkout.

| Path | Contents |
|---|---|
| `overlay/components/modal_browser/` | Rust modal core and its C++ bridge |
| `overlay/chrome/browser/ui/modal_browser/` | Modal controller, the shell's window and its engine bridge, config, preferences |
| `overlay/components/merlin_adblock/`, `overlay/chrome/{browser,renderer}/merlin_adblock/` | Ad blocker: Brave's engine, request interception, list updates, cosmetic filtering and scriptlets |
| `shell/` | The interface: a Rust and GPUI executable, the C ABI headers, and the Swift it keeps (WebKit pages, updates, the Dock tile) |
| `patches/` | Edits to Chromium's own files, one small patch each |
| `tools/` | `merlin`, `modalctl` and a fake-browser test harness for the C++ router |
| `tests/e2e/` | End-to-end tests that drive the assembled app ([how they work](tests/e2e/README.md)) |
| `scripts/` | Setup, build, test and packaging |

## Documentation

| | |
|---|---|
| [Interface](shell/README.md) | How the shell, the engine bridge and Chromium fit together |
| [Design](shell/crates/merlin-ui/DESIGN.md) | The interface's surfaces, type, colours, spacing and motion |
| [GPUI port](docs/gpui/README.md) | How the interface moved from React Native to Rust and GPUI |
| [Architecture](docs/ARCHITECTURE.md) | The modal input core, its Rust and C++ split, and the Chromium hooks it uses |
| [Capabilities](docs/CAPABILITIES.md) | What is supported, what falls back and what is unavailable, and how each is tested |
| [Testing](docs/TESTING.md) | Every test suite, what it proves and what CI runs |
| [End-to-end tests](tests/e2e/README.md) | How the app is tested from the outside |
| [Upstream](docs/UPSTREAM.md) | The Chromium pin, every patch, and how to rebase onto a new Stable release |
| [Release](docs/RELEASE.md) | Building, packaging and installing a release |
| [Release notes](docs/RELEASE_NOTES.md) | What changed, and known issues |
| [Privacy](docs/PRIVACY.md) | Every file, socket and piece of page data Merlin touches |
| [Configuration example](docs/config.example.toml) | Every `config.toml` option, commented |
| [Security policy](SECURITY.md) | Reporting problems and supported versions |

## Contributing

Bug reports and pull requests are welcome. Please include the version from
`chrome://version`, your macOS version, steps to reproduce, and whether stock
Chromium at the same version does the same.

## Security

Please don't report security problems in a public issue. Use **Report a
vulnerability** on this repository's
[Security tab](https://github.com/kylianmarceau/merlin/security), which opens
a private advisory ([SECURITY.md](SECURITY.md) has the details). Problems in Chromium itself belong in
[Chromium's tracker](https://www.chromium.org/Home/chromium-security/reporting-security-bugs/);
Merlin picks up the fix with its next Chromium update. Only the newest
release gets fixes.

## License

Merlin's code is released under the [BSD 3-Clause License](LICENSE).
Chromium and the other bundled software keep their own licences, listed in
the credits shipped with each release.

Merlin is built on [Chromium](https://www.chromium.org/). Its keyboard model
borrows heavily from Vim, Neovim, Vimium, qutebrowser and Tridactyl, its ad
blocking uses [Brave's adblock-rust](https://github.com/brave/adblock-rust),
and parts of its macOS interface and the order of its address-field
suggestions are adapted from [Ardia](https://github.com/ardia-browser/ardia)
(Apache 2.0; see [NOTICE](NOTICE)).
