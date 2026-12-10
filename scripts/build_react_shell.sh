#!/usr/bin/env bash
# Explicit, maintainer-run build of the React host. Does not rebuild Chromium.
set -euo pipefail
# CocoaPods fails with an encoding error under a non-UTF-8 locale.
export LANG="${LANG:-en_US.UTF-8}" LC_ALL="${LC_ALL:-en_US.UTF-8}"
[[ "$LC_ALL" == *UTF-8* ]] || export LC_ALL=en_US.UTF-8
cd "$(dirname "$0")/.."
ROOT="$PWD"
CONFIGURATION="${CONFIGURATION:-Release}"
DERIVED_DATA="${MERLIN_SHELL_DERIVED_DATA:-$ROOT/apps/browser/build/native}"
[[ "$CONFIGURATION" == Release || "$CONFIGURATION" == Debug ]] || {
  echo "CONFIGURATION must be Release or Debug" >&2; exit 1;
}
command -v node >/dev/null
command -v pnpm >/dev/null
command -v pod >/dev/null
command -v cargo >/dev/null
python3 scripts/sync_shell_headers.py --check
# The host's sources as the build starts, for its stamp afterwards.
snapshot="$(mktemp "${TMPDIR:-/tmp}/merlin-shell-sources.XXXXXX")"
trap 'rm -f "$snapshot"' EXIT
python3 scripts/stamp_build.py snapshot shell "$snapshot"
pnpm install --frozen-lockfile
pnpm ui:check
pnpm ui:test
(
  cd apps/browser/macos
  RCT_NEW_ARCH_ENABLED=0 pod install
)
# Expo registers a module only if autolinking found its podspec; without this
# the app builds but shows "Cannot find native module" at launch.
PROVIDER="apps/browser/macos/Pods/Target Support Files/Pods-MerlinShell-macOS/ExpoModulesProvider.swift"
for module in $(python3 -c 'import json,sys
for p in sys.argv[1:]: print(*json.load(open(p))["apple"]["modules"])' packages/engine/expo-module.config.json packages/shell/expo-module.config.json packages/webkit/expo-module.config.json); do
  grep -q "$module.self" "$PROVIDER" || {
    echo "Expo autolinking did not register $module; check its expo-module.config.json" >&2; exit 1;
  }
done
FORCE_BUNDLING=1 RCT_NEW_ARCH_ENABLED=0 xcodebuild \
  -workspace "$ROOT/apps/browser/macos/MerlinShell.xcworkspace" \
  -scheme MerlinShell-macOS -configuration "$CONFIGURATION" \
  -destination 'generic/platform=macOS' -derivedDataPath "$DERIVED_DATA" \
  ARCHS=arm64 ONLY_ACTIVE_ARCH=NO CODE_SIGNING_ALLOWED=NO \
  DEBUG_INFORMATION_FORMAT=dwarf-with-dsym build
APP="$DERIVED_DATA/Build/Products/$CONFIGURATION/MerlinShell.app"
# CocoaPods copies current resources into the existing product on incremental
# builds. Remove retired app icons before assembly can copy them onward.
for icon in "$APP/Contents/Resources"/MerlinAppIcon-*.png; do
  if [[ -f "$icon" && ! -f "$ROOT/packages/shell/macos/AppIcons/${icon##*/}" ]]; then
    rm -- "$icon"
  fi
done
# Remove previous openings from incremental host builds.
rm -f -- "$APP/Contents/Resources/MerlinNightWatch.mp4" "$APP/Contents/Resources/MerlinLighthouse.mp4"
# Packaging needs the host's symbols for crash reports (scripts/match_dsyms.py).
[[ -d "$APP.dSYM" ]] || { echo "xcodebuild wrote no $APP.dSYM" >&2; exit 1; }
# The Dock tile plug-in that keeps the chosen app icon after Merlin quits.
packages/shell/docktile/build.sh "$APP"
# The setup assistant installs a link to this bundled, signed CLI.
cli_target="$DERIVED_DATA/merlin-cli-target"
CARGO_PROFILE_RELEASE_DEBUG=1 cargo build --locked --release -p merlin --target-dir "$cli_target"
mkdir -p "$APP/Contents/Helpers"
install -m 755 "$cli_target/release/merlin" "$APP/Contents/Helpers/merlin"
# Incremental builds can retain the previous CLI in the app bundle.
rm -f -- "$APP/Contents/Helpers/browserctl"
xcrun dsymutil "$APP/Contents/Helpers/merlin" -o "$(dirname "$APP")/merlin.dSYM"
# What the host was built from, checked by assembly (scripts/lib/build_stamp.py).
python3 scripts/stamp_build.py shell "$APP" --since "$snapshot"
echo "React host: $APP"
echo "Next: assemble it with the rebuilt Chromium app using scripts/assemble_app.py --shell react."
