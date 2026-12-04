#!/usr/bin/env bash
# Rebuild the live sculpture, its first frame, and the matching movie with sound.
set -euo pipefail
cd "$(dirname "$0")/../../.."
art=branding/onboarding/flight
resources=packages/shell/macos/Onboarding
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
python3 "$art/sculpture.py"
# The landscape is West Candor Chasma, baked from the HiRISE survey. Run
# mars/fetch.sh <dir> once, then set MERLIN_MARS_DOWNLOADS=<dir> to rebake it.
if [ -n "${MERLIN_MARS_DOWNLOADS:-}" ]; then
  swiftc -O "$art/mars/bake.swift" -o "$work/bake"
  "$work/bake" "$art/mars/candor.json" "$MERLIN_MARS_DOWNLOADS" "$resources"
fi
swiftc -O packages/shell/macos/FlightRenderer.swift packages/shell/macos/PageDissolve.swift "$art/export.swift" -o "$work/render"
python3 "$art/score.py" "$work/score.wav"
"$work/render" 1600 1000 | ffmpeg -nostdin -hide_banner -loglevel error \
  -f rawvideo -pixel_format bgra -video_size 1600x1000 -framerate 60 -i - -i "$work/score.wav" \
  -vf scale=out_color_matrix=bt709:out_range=tv -c:v libx265 -tag:v hvc1 -preset medium -crf 24 -pix_fmt yuv420p -colorspace bt709 -color_primaries bt709 -color_trc bt709 \
  -c:a aac -b:a 160k -movflags +faststart "$work/MerlinFlight.mp4"
ffmpeg -nostdin -loglevel error -i "$work/MerlinFlight.mp4" -frames:v 1 -q:v 3 "$work/flight-poster.jpg"
ffmpeg -nostdin -loglevel error -i "$work/MerlinFlight.mp4" -map 0:a:0 -c:a copy -movflags +faststart "$work/MerlinFlight.m4a"
mv "$work/MerlinFlight.mp4" "$work/MerlinFlight.m4a" "$resources/"
mv "$work/flight-poster.jpg" apps/browser/src/components/onboarding/
"$work/render" 1920 1080 mist | ffmpeg -nostdin -hide_banner -loglevel error \
  -f rawvideo -pixel_format bgra -video_size 1920x1080 -i - -frames:v 1 -q:v 2 "$work/silver-mist.jpg"
mv "$work/silver-mist.jpg" apps/browser/src/components/onboarding/
