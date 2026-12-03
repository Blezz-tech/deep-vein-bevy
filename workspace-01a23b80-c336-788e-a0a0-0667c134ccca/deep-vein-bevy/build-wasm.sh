#!/usr/bin/env bash
# Сборка браузерного билда: Rust -> wasm32 -> wasm-bindgen -> wasm-opt -> web/ + gzip.
#
# Почему такие имена: прокси превью рвал передачу файла `*_bg.wasm`, поэтому
# модуль лежит как `engine.bin` (application/octet-stream) и отдаётся ещё и
# сжатым. wasm-opt режет 16.6 МБ -> 12.3 МБ (gzip -> 4.8 МБ).
set -euo pipefail
cd "$(dirname "$0")"

WASM_OPT="${WASM_OPT:-wasm-opt}"
if ! command -v "$WASM_OPT" >/dev/null 2>&1; then
  if [ -x /home/user/native-libs/usr/bin/wasm-opt ]; then
    WASM_OPT=/home/user/native-libs/usr/bin/wasm-opt
    export LD_LIBRARY_PATH="/home/user/native-libs/usr/lib/x86_64-linux-gnu:${LD_LIBRARY_PATH:-}"
  else
    echo "wasm-opt не найден: размер модуля останется ~16.6 МБ (это нормально, но грузиться будет дольше)"
    WASM_OPT=""
  fi
fi

# rustup есть не везде (в NixOS-тулчейне из rust-overlay его нет — там цель
# уже включена в devShell).
if command -v rustup >/dev/null 2>&1; then
  rustup target add wasm32-unknown-unknown
fi
cargo build --profile wasm-release --target wasm32-unknown-unknown

rm -rf web/pkg
mkdir -p web/pkg
wasm-bindgen --out-dir /tmp/dvl-pkg --target web \
  target/wasm32-unknown-unknown/wasm-release/deep-vein-logistics.wasm

if [ -n "$WASM_OPT" ]; then
  "$WASM_OPT" -Oz --strip-debug --strip-producers -all /tmp/dvl-pkg/deep-vein-logistics_bg.wasm -o web/pkg/engine.bin
else
  cp /tmp/dvl-pkg/deep-vein-logistics_bg.wasm web/pkg/engine.bin
fi

# JS-обёртку переименовываем вместе с модулем и правим ссылку внутри.
sed 's/deep-vein-logistics_bg\.wasm/engine.bin/g' /tmp/dvl-pkg/deep-vein-logistics.js > web/pkg/engine.js

gzip -9 -kf web/pkg/engine.bin
gzip -9 -kf web/pkg/engine.js

cp index.html web/index.html
ls -la web/pkg
echo "WASM build ready in web/"
echo "Запуск: python3 web/serve.py 8080"
