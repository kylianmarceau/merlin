#!/usr/bin/env bash
# Download the survey of West Candor Chasma that the intro is built from,
# keeping only the crops bake.swift reads. The products are public domain.
#   HiRISE DTM:   DTEEC_001918_1735_001984_1735_U01.IMG (1 m posts; only rows 700-5499 are fetched)
#   HiRISE photo: PSP_001918_1735_RED_A_01_ORTHO.JP2 (0.25 m; deleted once cropped)
#     credit: NASA/JPL/University of Arizona
#   MOLA:         megt00n270hb.img, 128 pixels per degree (only 2-11 S, 277-291 E is fetched)
#     credit: NASA/GSFC, MOLA Science Team
# Needs curl, python3 and opj_decompress (Homebrew: openjpeg).
# Usage: fetch.sh <download dir>
set -euo pipefail
out=${1:?download dir}
mkdir -p "$out"
base=https://www.uahirise.org/PDS/DTM/PSP/ORB_001900_001999/PSP_001918_1735_PSP_001984_1735
dtm=$base/DTEEC_001918_1735_001984_1735_U01.IMG
photo=$base/PSP_001918_1735_RED_A_01_ORTHO.JP2

# Fetch byte range $2-$3 of $1 into $4, in parallel pieces, checking each length.
ranged() {
  local url=$1 start=$2 end=$3 file=$4 parts=12
  local size=$((end - start + 1)) chunk=$(( (end - start + 1 + parts - 1) / parts ))
  for i in $(seq 0 $((parts - 1))); do
    (
      s=$((start + i * chunk)); e=$((s + chunk - 1)); [ $e -gt $end ] && e=$end
      for try in 1 2 3 4 5; do
        curl -sf --max-time 900 -r $s-$e -o "$file.part$i" "$url" || true
        [ "$(stat -f %z "$file.part$i" 2>/dev/null)" = $((e - s + 1)) ] && exit 0
      done
      exit 1
    ) &
  done
  wait
  cat $(for i in $(seq 0 $((parts - 1))); do echo "$file.part$i"; done) > "$file"
  rm -f "$file".part*
  [ "$(stat -f %z "$file")" = $size ] || { echo "incomplete download: $url" >&2; exit 1; }
}

# The DTM keeps its one-record label; bake.swift is told which row follows it.
record=25472
ranged "$dtm" 0 $((record - 1)) "$out/candor.label"
ranged "$dtm" $((record + 700 * record)) $((record + 5500 * record - 1)) "$out/candor.rows"
cat "$out/candor.label" "$out/candor.rows" > "$out/candor.IMG"
rm "$out/candor.label" "$out/candor.rows"

size=$(curl -sI "$photo" | awk 'tolower($1)=="content-length:"{print $2}' | tr -d '\r')
ranged "$photo" 0 $((size - 1)) "$out/candor.JP2"
# Overview at 0.5 m over the whole crop; the close photograph at full 0.25 m.
opj_decompress -i "$out/candor.JP2" -r 1 -d 5600,2800,21600,22000 -o "$out/candor-far.pgm" >/dev/null
opj_decompress -i "$out/candor.JP2" -d 9600,14800,17200,19600 -o "$out/candor-near.pgm" >/dev/null
rm "$out/candor.JP2"
# The canyon walls around the survey, from MOLA.
python3 "$(dirname "$0")/mola.py" \
  https://pds-geosciences.wustl.edu/mgs/mgs-m-mola-5-megdr-l3-v1/mgsl_300x/meg128/megt00n270hb.img \
  "$out/candor-mola.i16" 256 1408 896 2688 11520
echo "Downloaded to $out"
