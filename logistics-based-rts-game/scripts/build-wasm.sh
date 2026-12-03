#!/usr/bin/env bash
# Сборка Rust-ядра симуляции в WASM и упаковка в src/dvl/wasmData.ts (base64).
# Запускать после изменений в deep-vein/sim:  bash scripts/build-wasm.sh
set -euo pipefail
cd "$(dirname "$0")/.."
( cd deep-vein && cargo build --release -p deep-vein-sim --target wasm32-unknown-unknown --lib )
WASM=deep-vein/target/wasm32-unknown-unknown/release/deep_vein_sim.wasm
B64=$(base64 -w0 "$WASM")
printf '// АВТОГЕНЕРАЦИЯ: scripts/build-wasm.sh (Rust-ядро deep-vein/sim → wasm32-unknown-unknown).\nexport const WASM_BASE64 = "%s";\n' "$B64" > src/dvl/wasmData.ts
echo "OK: $(stat -c%s "$WASM") байт wasm → src/dvl/wasmData.ts"
