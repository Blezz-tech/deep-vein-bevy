#!/usr/bin/env bash
# Build the deterministic sim core (crates/sim) to wasm32 and embed it into the
# web shell as base64. Run after any change in crates/sim:
#   ./scripts/build-sim-wasm.sh
# Then rebuild the web app:  npm run build --prefix web
#
# The sim exposes a plain C ABI without imports, so no wasm-bindgen step is
# needed: the single .wasm file is loaded directly by web/src/dvl/wasm.ts.
set -euo pipefail
cd "${0%/*}/.." || exit 1

for tool in cargo base64; do
  command -v "$tool" >/dev/null || { echo "Required tool not found: $tool" >&2; exit 1; }
done

cargo build --locked --release -p deep-vein-sim --target wasm32-unknown-unknown --lib

WASM="${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/deep_vein_sim.wasm"
[ -f "$WASM" ] || { echo "Expected output not found: $WASM" >&2; exit 1; }

OUT="web/src/dvl/wasmData.ts"
tmp="$(mktemp web/src/dvl/.wasmData-XXXXXX.ts)"
trap 'rm -f "$tmp"' EXIT
{
  printf '// АВТОГЕНЕРАЦИЯ: scripts/build-sim-wasm.sh (Rust-ядро crates/sim → wasm32-unknown-unknown).\n'
  printf 'export const WASM_BASE64 = "'
  base64 -w0 "$WASM"
  printf '";\n'
} > "$tmp"
mv "$tmp" "$OUT"
trap - EXIT
echo "OK: $(wc -c < "$WASM") bytes wasm → $OUT"
