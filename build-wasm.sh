#!/usr/bin/env bash
# Build into a temporary directory; keep the last working web build on failure.
set -euo pipefail
cd "$(dirname "$0")"
for tool in cargo wasm-bindgen python3 gzip; do
  command -v "$tool" >/dev/null || { echo "Required tool not found: $tool" >&2; exit 1; }
done
expected=$(python3 -c 'import tomllib; print(next(p["version"] for p in tomllib.load(open("Cargo.lock", "rb"))["package"] if p["name"] == "wasm-bindgen"))')
actual=$(wasm-bindgen --version)
if [[ "$actual" != "wasm-bindgen $expected" ]]; then
  echo "Install matching CLI: cargo install wasm-bindgen-cli --version $expected --locked" >&2
  exit 1
fi
cargo build --locked --profile wasm-release --target wasm32-unknown-unknown
stage=$(mktemp -d web/.build-XXXXXX)
trap 'rm -rf "$stage"' EXIT
wasm-bindgen --out-dir "$stage/bindgen" --target web \
  "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/wasm-release/deep-vein-logistics.wasm"
mkdir "$stage/pkg"
WASM_OPT="${WASM_OPT:-wasm-opt}"
if command -v "$WASM_OPT" >/dev/null; then
  "$WASM_OPT" -Oz --strip-debug --strip-producers -all \
    "$stage/bindgen/deep-vein-logistics_bg.wasm" -o "$stage/pkg/engine.bin"
else
  echo "wasm-opt unavailable: publishing unoptimized WASM" >&2
  cp "$stage/bindgen/deep-vein-logistics_bg.wasm" "$stage/pkg/engine.bin"
fi
sed 's/deep-vein-logistics_bg\.wasm/engine.bin/g' \
  "$stage/bindgen/deep-vein-logistics.js" > "$stage/pkg/engine.js"
gzip -9 -n -k "$stage/pkg/engine.bin" "$stage/pkg/engine.js"
rm -rf web/pkg
mv "$stage/pkg" web/pkg
cp index.html web/index.html
echo "WASM build ready. Run: python3 web/serve.py 4173"
