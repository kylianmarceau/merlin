#!/usr/bin/env bash
# Explicit, maintainer-run build of the GPUI shell (shell/). Does not rebuild
# Chromium. Writes MerlinShell.app beside Cargo's output, with the resources,
# Dock tile plug-in and CLI the React host carried, and stamps it for
# scripts/assemble_react_app.py --shell gpui.
#
#   scripts/build_gpui_shell.sh              # release
#   PROFILE=dev scripts/build_gpui_shell.sh  # unoptimized, for debugging
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT="$PWD"
PROFILE="${PROFILE:-release}"
case "$PROFILE" in
  release) PROFILE_DIR=release ;;
  dev) PROFILE_DIR=debug ;;
  *) echo "PROFILE must be release or dev" >&2; exit 1 ;;
esac
TARGET="$ROOT/shell/target"
APP="$TARGET/$PROFILE_DIR/MerlinShell.app"
command -v cargo >/dev/null
command -v xcrun >/dev/null
python3 scripts/sync_shell_headers.py --check
# The shell's sources as the build starts, for its stamp afterwards.
snapshot="$(mktemp "${TMPDIR:-/tmp}/merlin-shell-sources.XXXXXX")"
trap 'rm -f "$snapshot"' EXIT
python3 scripts/stamp_build.py snapshot shell "$snapshot"
cargo build --locked --profile "$PROFILE" --manifest-path shell/Cargo.toml -p merlin-shell

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" "$APP/Contents/Helpers"
install -m 755 "$TARGET/$PROFILE_DIR/Merlin" "$APP/Contents/MacOS/Merlin"
printf 'APPL????' > "$APP/Contents/PkgInfo"
# Assembly keeps Chromium's Info.plist and takes only the keys it lists from
# this one, so this needs just what identifies the product and those keys.
python3 - "$APP/Contents/Info.plist" <<'PY'
import plistlib, sys
plistlib.dump({
    'CFBundleDevelopmentRegion': 'en',
    'CFBundleDisplayName': 'Merlin',
    'CFBundleExecutable': 'Merlin',
    'CFBundleIdentifier': 'io.github.kylianmarceau.merlin',
    'CFBundleInfoDictionaryVersion': '6.0',
    'CFBundleName': 'Merlin',
    'CFBundlePackageType': 'APPL',
    'CFBundleShortVersionString': '1.0',
    'CFBundleVersion': '1',
    'LSMinimumSystemVersion': '14.0',
    'NSPrincipalClass': 'NSApplication',
    'ATSApplicationFontsPath': 'OnboardingFonts',
    'NSAppTransportSecurity': {'NSAllowsArbitraryLoads': True,
                               'NSExceptionDomains': {'localhost': {'NSExceptionAllowsInsecureHTTPLoads': True}}},
}, open(sys.argv[1], 'wb'))
PY
# The resources packages/shell/MerlinShellViews.podspec gave the React host.
onboarding=packages/shell/macos/Onboarding
for resource in packages/shell/macos/AppIcons/*.png "$onboarding/MerlinTutorial.html" "$onboarding/OnboardingFonts" \
    "$onboarding"/Merlin{Alpenglow,Aurora}.jpg "$onboarding/PageDissolve.msl" \
    "$onboarding"/MerlinFlight.{grains,contour,jpg,basin.jpg,basin-wide.jpg,ridge.jpg,far.jpg,sdf,terrain,msl,mp4,m4a} \
    apps/browser/macos/PrivacyInfo.xcprivacy; do
  ditto "$resource" "$APP/Contents/Resources/${resource##*/}"
done
# Packaging needs the shell's symbols for crash reports (scripts/match_dsyms.py).
xcrun dsymutil "$APP/Contents/MacOS/Merlin" -o "$APP.dSYM"
# The Dock tile plug-in that keeps the chosen app icon after Merlin quits.
packages/shell/docktile/build.sh "$APP"
# The setup assistant installs a link to this bundled, signed CLI.
cli_target="$TARGET/merlin-cli"
CARGO_PROFILE_RELEASE_DEBUG=1 cargo build --locked --release -p merlin --target-dir "$cli_target"
install -m 755 "$cli_target/release/merlin" "$APP/Contents/Helpers/merlin"
xcrun dsymutil "$APP/Contents/Helpers/merlin" -o "$(dirname "$APP")/merlin.dSYM"
# What the shell was built from, checked by assembly (scripts/lib/build_stamp.py).
python3 scripts/stamp_build.py shell "$APP" --since "$snapshot"
echo "GPUI shell: $APP"
echo "Next: scripts/assemble_react_app.py --shell gpui --shell-app \"$APP\" ..."
