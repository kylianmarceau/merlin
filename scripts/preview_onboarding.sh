#!/usr/bin/env bash
# Replay first launch in its own profile, settings and workspace.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
app="${1:-$root/apps/browser/build/silver-setup/Merlin.app}"
if [[ $# -eq 0 && ! -d "$app" ]]; then
  app="$root/apps/browser/build/assembled/Merlin.app"
fi
if [[ ! -x "$app/Contents/MacOS/Merlin" ]]; then
  echo "Pass the path to an assembled Merlin.app as the first argument." >&2
  exit 1
fi
# UserDefaults and WebKit also identify the app by its bundle ID. A new
# Chromium profile alone would still let the preview change the normal shell.
preview="$(mktemp -d /private/tmp/merlin-onboarding-preview.XXXXXX)"
bundle="io.github.kylianmarceau.merlin.preview.${preview##*.}"
copy="$preview/Merlin.app"
cp -cR "$app" "$copy" 2>/dev/null || ditto "$app" "$copy"
# A quarantined copy may be translocated and launched without the profile arguments.
xattr -dr com.apple.quarantine "$copy"
/usr/libexec/PlistBuddy -c "Set :CFBundleIdentifier $bundle" "$copy/Contents/Info.plist"
python3 "$root/scripts/sign_app.py" "$copy" >/dev/null
mkdir "$preview/config" "$preview/data" "$preview/webkit"
open -n -a "$copy" --env "XDG_CONFIG_HOME=$preview/config" --env "XDG_DATA_HOME=$preview/data" \
  --env "MERLIN_WEBKIT_TEST_FOLDER=$preview/webkit" --args "--modal-browser-socket=$preview/control.sock" \
  "--user-data-dir=$preview/profile" --use-mock-keychain --no-default-browser-check --window-size=1150,760 about:blank
echo "Onboarding preview: $preview"
