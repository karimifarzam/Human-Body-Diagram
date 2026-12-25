#!/usr/bin/env bash
# Compile the engine for the browser: a small WebGPU build and a WebGL2 fallback.
set -euo pipefail
cd "$(dirname "$0")"
out=app/src/engine
build() {
  CARGO_TARGET_DIR=target/$1 cargo build --profile web --target wasm32-unknown-unknown -p engine --no-default-features --features "$1"
  wasm-bindgen --target web --out-dir "$out/$1" --out-name engine "target/$1/wasm32-unknown-unknown/web/engine.wasm"
  # binaryen comes with the app's development packages
  # Only features that Safari, Chrome and Firefox have all shipped
  app/node_modules/.bin/wasm-opt -O2 --enable-bulk-memory --enable-bulk-memory-opt --enable-sign-ext --enable-mutable-globals --enable-nontrapping-float-to-int --enable-reference-types --enable-multivalue "$out/$1/engine_bg.wasm" -o "$out/$1/engine_bg.wasm"
}
for f in "${@:-webgpu webgl}"; do for k in $f; do build "$k"; done; done
ls -l "$out"/*/engine_bg.wasm
