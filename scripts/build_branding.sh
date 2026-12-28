#!/usr/bin/env bash
# Regenerates Merlin's product tiles, favicons, glyphs, wordmarks, new tab art
# and app icons from the painted tulip (branding/tulip). The macOS asset catalog
# is compiled with Chromium's tools/mac/icons/compile_car.py (Xcode 26+ and the
# checkout). Needs a Python with numpy and pillow (PYTHON=...). TULIP_ART=<folder>
# takes the pictures from an earlier branding/tulip/build.sh and doesn't paint.
# Commit the in-tree build outputs after changing the artwork.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT="$PWD"
CHROMIUM_DIR="${CHROMIUM_DIR:-$HOME/chromium}"
SRC="$CHROMIUM_DIR/src"
MAC="$ROOT/overlay/chrome/app/theme/merlin/mac"
XC="$MAC/Assets.xcassets"
START="$ROOT/shell/assets/start"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
ART="${TULIP_ART:-$work/art}"
[[ -n "${TULIP_ART:-}" ]] || "$ROOT/branding/tulip/build.sh" "$ART"
python3 "$ROOT/scripts/merlin_mark.py" --write
swiftc -module-cache-path "$work/swift-cache" -O "$ROOT/scripts/render_svg.swift" -o "$work/render_svg"
swiftc -module-cache-path "$work/swift-cache" -O "$ROOT/scripts/render_wordmark.swift" -o "$work/render_wordmark"
# The painted tile in the size asked for: each is drawn for its own size.
render() { cp "$ART/tile-$2.png" "$1"; }

# Product tiles, template glyph and password favicon at every resource scale.
for s in 64 128 256; do
  render "$ROOT/overlay/chrome/app/theme/merlin/product_logo_$s.png" "$s"
done
"$work/render_svg" "$ROOT/branding/merlin-mono.svg" "$ROOT/overlay/chrome/app/theme/merlin/product_logo_22_mono.png" 22
for scale in 1 2; do
  theme="$ROOT/overlay/chrome/app/theme/default_$((scale * 100))_percent/merlin"
  components="$ROOT/overlay/components/resources/default_$((scale * 100))_percent/merlin"
  for s in 16 32; do
    render "$theme/product_logo_$s.png" $((s * scale))
  done
  render "$components/favicon_product.png" $((16 * scale))
  "$work/render_svg" "$ROOT/branding/merlin-password-favicon.svg" "$theme/favicon_password_manager.png" $((16 * scale))
  for variant in normal white; do
    suffix=""; ink="191A1C"
    if [[ "$variant" == white ]]; then suffix="_white"; ink="F1F0EC"; fi
    "$work/render_wordmark" "$ART/tile-$((32 * scale)).png" "$ROOT/branding/merlin-wordmark-toolbar-mask.png" "$theme/product_logo_name_22$suffix.png" $((22 * scale)) "$ink"
    "$work/render_wordmark" "$ART/tile-$((32 * scale)).png" "$ROOT/branding/merlin-wordmark-version-mask.png" "$components/product_logo$suffix.png" $((32 * scale)) "$ink"
  done
done

# The new tab pages' tulips, moved by merlin-ui and start_page.
cp "$ART/new-tab/tulip-petals.png" "$START/"
for page in keycap merlin98; do
  cp "$ART/new-tab/$page/"*.png "$ROOT/shell/crates/merlin-shell/src/start_page/art/$page/"
done

# The New Tab button uses a small monochrome terminal prompt in both themes.
render_start_prompt() {
  local name="$1" ink="$2"
  python3 "$ROOT/scripts/merlin_mark.py" --start-prompt "$ink" > "$work/prompt.svg"
  "$work/render_svg" "$work/prompt.svg" "$START/$name.png" 18
  "$work/render_svg" "$work/prompt.svg" "$START/$name@2x.png" 36
}
render_start_prompt merlin-prompt '#1F2421'
render_start_prompt merlin-prompt-light '#FFFFFF'

# Every app icon Settings offers, on macOS's standard footprint, for the Dock.
rm -f "$ROOT/shell/resources/AppIcons/"*.png
cp "$ART/icons/"*.png "$ROOT/shell/resources/AppIcons/"

# Icon Composer supplies the background and system mask. Give it the painted
# tulip alone so macOS can restyle the foreground and background separately,
# and the white one for dark icons.
rm -rf "$MAC/AppIcon.icon"
cp -R "$ART/AppIcon.icon" "$MAC/AppIcon.icon"

# Pre-macOS 26 app icon and the document badge, in the asset catalog.
for s in 16 32 64 128 256 512; do
  cp "$ART/icon-$s.png" "$XC/AppIcon.appiconset/appicon_$s.png"
done
cp "$ART/icon-256.png" "$XC/Icon.iconset/icon_256x256.png"
cp "$ART/icon-512.png" "$XC/Icon.iconset/icon_256x256@2x.png"

# The logo at full size, for the README and artwork tools.
cp "$ART/icon-1024.png" "$ROOT/branding/merlin-tulip.png"

# Use Chromium's tool to write its 1x-only compatibility icon.
[[ -f "$SRC/tools/mac/icons/compile_car.py" ]] ||
  { echo "No Chromium checkout at $SRC; Assets.car not rebuilt" >&2; exit 1; }
xcrun clang -fobjc-arc -framework Foundation -framework CoreGraphics \
  "$SRC/tools/mac/icons/makeicns2.m" -o "$work/makeicns2"
mkdir "$work/app.iconset"
for s in 16 32 128 256 512; do
  cp "$XC/AppIcon.appiconset/appicon_$s.png" "$work/app.iconset/$s.png"
done
"$work/makeicns2" "$work/app.iconset"
cp "$work/app.icns" "$MAC/app.icns"
python3 "$SRC/tools/mac/icons/compile_car.py" "$XC"
echo "Rebuilt: $MAC/{app.icns,Assets.car}"
