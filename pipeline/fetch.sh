#!/usr/bin/env bash
# Collects the source models in a work folder, about 280 MB of downloads.
#   pipeline/fetch.sh <work dir>
# Needs git, curl, tar, unzip and bsdtar or 7z.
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
# A scanned woman's pelvis and thigh bones, from the Human Reference Atlas (CC BY 4.0)
mkdir -p hra
for f in pelvis-female/v1.3/assets/3d-vh-f-pelvis knee-female-left/v1.3/assets/3d-vh-f-knee-l knee-female-right/v1.3/assets/3d-vh-f-knee-r; do
  [ -f "hra/${f##*/}.glb" ] || curl -fL -o "hra/${f##*/}.glb" "https://cdn.humanatlas.io/digital-objects/ref-organ/$f.glb"
done
# The skin and the shapes of MakeHuman (CC0), as the package Anny brings them along
if [ ! -d mpfb2 ]; then
  curl -fL -o anny.tar.gz https://files.pythonhosted.org/packages/2f/8b/e62b5ce45f234d0f8ee07956d7fa3ef831debdb427e50b07128e5281e017/anny-0.6.2.tar.gz
  tar -xzf anny.tar.gz anny-0.6.2/src/anny/data/mpfb2
  mv anny-0.6.2/src/anny/data/mpfb2 mpfb2
fi
