#!/usr/bin/env bash
# scripts/build-npm.sh
# Builds the npm package `tickstep-wasm` into ./pkg (ES module, works in
# browsers and bundlers like Vite/Next/webpack) and a Node build into
# ./pkg-node used by the smoke test.
set -euo pipefail
cd "$(dirname "$0")/.."

command -v wasm-pack >/dev/null || { echo "wasm-pack missing: cargo install wasm-pack"; exit 1; }

wasm-pack build --release --target web --out-dir pkg --out-name tickstep -- --features wasm
wasm-pack build --release --target nodejs --out-dir pkg-node --out-name tickstep -- --features wasm

node scripts/patch-package.mjs pkg
cp npm/README.md pkg/README.md
rm -f pkg/.gitignore pkg-node/.gitignore

echo "Built pkg/ ($(du -h pkg/tickstep_bg.wasm | cut -f1) wasm)"
