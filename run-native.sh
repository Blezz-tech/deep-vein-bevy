#!/usr/bin/env bash
# Быстрые итерации: dev-профиль + динамическая линковка Bevy вместо долгого
# релиза (см. .cargo/config.toml и [profile.dev] в Cargo.toml). Cargo, как
# и раньше, сначала проверяет свежесть исходников.
# DVL_RELEASE=1 — собрать и запустить релиз (долго, максимум FPS).
set -euo pipefail
cd "$(dirname "$0")"
if [ "${DVL_RELEASE:-0}" = "1" ]; then
  exec cargo run --locked --release -p deep-vein-bevy -- "$@"
fi
exec cargo run --locked -p deep-vein-bevy --features bevy/dynamic_linking -- "$@"
