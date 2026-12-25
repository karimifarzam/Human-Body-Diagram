#!/usr/bin/env bash
# From the source models to the files the app loads.
#   pipeline/run.sh <work dir> [--fast]
# The work dir is the one pipeline/fetch.sh filled; it receives raw/ and out/.
# Needs Python with bpy, numpy, scipy and trimesh (name it in $PYTHON), and Rust.
# --fast casts fewer rays for the baked shade, for trying things out.
# The woman's body is made from the man's once, into raw/woman.json and what goes with it. Delete that file to
# make it again, as after a change to the man's shape or to pipeline/female.
set -euo pipefail
work=$(cd "$1" && pwd)
fast=${2:-}
cd "$(dirname "$0")/.."
py=${PYTHON:-python3}
mkdir -p "$work/raw" "$work/out"
if [ ! -f "$work/raw/raw.json" ]; then
  $py -I pipeline/extract.py "$work/Z-Anatomy/Startup.blend" "$work/Z-Biomechanics/Startup.blend" "$work/raw"
  cp "$work/FJ3145.obj" "$work/raw/kidney_l.obj"
  cp "$work/FJ3147.obj" "$work/raw/kidney_r.obj"
fi
$py -I pipeline/skin.py "$work/raw"
cargo build --release -p bake
if [ ! -f "$work/raw/woman.json" ]; then
  mkdir -p "$work/male"
  ./target/release/bake "$work/raw" "$work/male" --shape
  for step in match form pelvis bones muscles skin groin room groin parts export; do
    echo "her body: $step"
    WORK="$work" $py "pipeline/female/$step.py"
  done
fi
./target/release/bake "$work/raw" "$work/out" $fast
$py -I pipeline/content.py . "$work/raw" "$work/out" "$work/TA2.csv" "$work/out"
# Static hosts do not all compress JSON, so it ships compressed
for f in atlas content about near; do gzip -9 -n -c "$work/out/$f.json" > "$work/out/$f.bin"; done
if [ -z "$fast" ]; then
  rm -f app/public/atlas/*.bin
  cp "$work"/out/*.bin app/public/atlas/
fi
