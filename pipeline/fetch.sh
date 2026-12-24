#!/usr/bin/env bash
# Collects the source models in a work folder, about 230 MB of downloads.
#   pipeline/fetch.sh <work dir>
# Needs git, curl, unzip and bsdtar or 7z.
set -euo pipefail
mkdir -p "$1"
cd "$1"
# Z-Anatomy, its biomechanics edition, and the table of anatomical terms (CC BY-SA 4.0)
[ -d models-of-human-anatomy ] || git clone --depth 1 https://github.com/Z-Anatomy/models-of-human-anatomy
unzip -qn models-of-human-anatomy/Z-Anatomy.zip
if [ ! -d Z-Biomechanics ]; then
  if command -v bsdtar > /dev/null; then bsdtar -xf models-of-human-anatomy/Z-Biomechanics.7z; else 7z x -y models-of-human-anatomy/Z-Biomechanics.7z > /dev/null; fi
fi
cp models-of-human-anatomy/TA2.csv .
# Both kidneys, from BodyParts3D (CC BY 4.0): those in Z-Anatomy may not be used commercially
[ -f bodyparts3d.zip ] || curl -fL -o bodyparts3d.zip https://dbarchive.biosciencedbc.jp/data/bodyparts3d/LATEST/partof_BP3D_4.0_obj_99.zip
unzip -qnj bodyparts3d.zip '*/FJ3145.obj' '*/FJ3147.obj'
