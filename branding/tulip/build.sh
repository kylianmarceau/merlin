#!/bin/bash
# Paints the tulip in every colour and writes the pictures the app is made from into a folder, new tab pages'
# tulips in its new-tab folder (about four minutes and 2 GB of scratch space).
# scripts/build_branding.sh runs it and puts them in place.
# Usage: build.sh <output folder>. Needs Xcode's clang, and a Python with numpy and pillow (PYTHON=...).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; out="$1"; py="${PYTHON:-python3}"; mkdir -p "$out"
work="$(mktemp -d)"; trap 'rm -rf "$work"' EXIT
export PYTHONDONTWRITEBYTECODE=1
clang -O3 -ffast-math -o "$work/paint" "$here/paint.c"
"$py" "$here/strokes.py" "$work/full.txt"
"$py" "$here/strokes.py" "$work/small.txt" 29.5     # 32 and 64px: larger flower, stem exactly 2px at 32
"$py" "$here/strokes.py" "$work/tiny.txt" 59        # 16px: stem exactly 2px
# The new tab pages move each petal by itself, so each is painted whole, as if the others weren't there.
sed 's/Layer \*l = &L\[i\]; outline(l);/& if (c > 5 \&\& i != atoi(v[5])) { memset(l->mask, 0, N * 4); l->ns = 0; }/' "$here/paint.c" > "$work/solo.c"
if cmp -s "$here/paint.c" "$work/solo.c"; then echo "paint.c has changed: a petal can't be painted by itself" >&2; exit 1; fi
clang -O3 -ffast-math -I"$here" -o "$work/solo" "$work/solo.c"
for i in 1 2 3; do "$work/solo" "$work/full.txt" "$work/p$i.bin" 2 1 $i; done
"$py" "$here/new_tab.py" "$work" "$here/../../shell/crates/merlin-shell/src/start_page/art" "$out/new-tab"
rm "$work"/p?.bin
"$work/paint" "$work/full.txt" "$work/full.bin" 4
"$work/paint" "$work/small.txt" "$work/small.bin" 2 .45
"$work/paint" "$work/tiny.txt" "$work/tiny.bin" 2 .3
make() { "$py" "$here/export.py" "$out" "$work/full.bin" "$work/small.bin" "$work/tiny.bin" "$@"; }
make paper butter poppy raspberry tangerine mint & a=$!
make blush sunshine parade cobalt crocus & b=$!
make lilac snow night-queen terracotta midnight ink & c=$!
wait $a; wait $b; wait $c
