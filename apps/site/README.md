# Merlin website

The public site for Merlin: one static page, no build step and no dependencies.
`index.html`, `styles.css` and `main.js` are the whole site. Fonts come from
Google Fonts.

```bash
cd apps/site
python3 -m http.server 8765      # then open http://127.0.0.1:8765
```

Serve it over HTTP rather than opening the file directly, so the films load
and the release lookup works. Any static host works, GitHub Pages included:
publish this folder as the site root.

## What's on the page

- **Hero.** The six painted Night Watch scenes play in turn, each going from
  night to dawn. The round buttons pick a scene.
- **Live demo.** A small Merlin window that uses the real key bindings: `f`/`F`
  hints, `j`/`k`, `gg`/`G`, `J`/`K`, `H`/`L`, `t`, `o`, `b`, `d`, `u`, `yy`,
  `:` or `⌘K`, `⌃W v`/`s`/`w`/`o`, `⌘S`, `g w` for the Work space, and `?`.
  Pausing after `g`, `y` or `⌃W` lists the keys that can follow. The
  on-screen keys drive it on touch screens.
- **Site-wide keys.** Anywhere on the page, `f` labels every link and button,
  `j`/`k` scroll, `gg`/`G` jump to the top or bottom and `?` shows these keys.
- **Benchmarks.** The numbers are in `BENCH` in `main.js` and in the four stat
  cards and the "Where others win" list in `index.html`. Update all three, and
  the method paragraph under them, when a new comparison is run.
- **Latest release.** `main.js` asks the GitHub API for the latest release.
  It uses the answer to update the version pill and to point the DMG button at
  the `arm64.dmg` asset. If the request fails, the links fall back to the
  Releases page.

## Assets

`assets/scenes/*.mp4` are web encodes of
`branding/onboarding/studies/*_paint.mp4` (1440 px wide, H.264, no audio).
The part where the film shows its "Merlin" title (4.15 s to 6.4 s) is cut out
with a 0.7 s dissolve, because the page has its own headline:

```bash
for s in alpine aurora lighthouse dunes moor tundra; do
  ffmpeg -i branding/onboarding/studies/${s}_paint.mp4 -filter_complex \
    "[0:v]trim=0:4.15,setpts=PTS-STARTPTS[a];[0:v]trim=start=6.40,setpts=PTS-STARTPTS[b];[a][b]xfade=transition=fade:duration=0.7:offset=3.45,scale=1440:-2,format=yuv420p[v]" \
    -map "[v]" -an -c:v libx264 -preset slow -crf 27 -movflags +faststart apps/site/assets/scenes/$s.mp4
done
```

The posters (`assets/scenes/*.jpg`) are the studies' `*_paint-poster.jpg`
files, scaled to 1440 px. `assets/icons/` holds the seventeen app icons from
`shell/resources/AppIcons/`, scaled to 320 px. The mark and favicon are copies
of the ones in `branding/`.
