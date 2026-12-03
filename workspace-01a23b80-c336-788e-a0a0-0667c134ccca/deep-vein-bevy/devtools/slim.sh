#!/usr/bin/env bash
# Приводит воркспейс в «снапшот-бюджет»: чистит кеши сборки, тулчейн и
# браузерные кеши тестов. Исходники, готовый WASM-билд и ассеты не трогает.
#
#   ./devtools/slim.sh          — безопасная чистка (target, node_modules, .cargo, .rustup, ms-playwright)
#   ./devtools/slim.sh --dry    — только показать размеры
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
ROOT="$(pwd)"
HOME_DIR="$(dirname "$ROOT")"

show() {
  echo "== размеры =="
  for d in "$ROOT/target" "$ROOT/node_modules" "$HOME_DIR/.cargo" "$HOME_DIR/.rustup" "$HOME_DIR/.cache/ms-playwright" "$HOME_DIR/.npm"; do
    [ -e "$d" ] || continue
    printf "%-46s %6s файлов  %s\n" "${d#$HOME_DIR/}" "$(find "$d" -type f 2>/dev/null | wc -l)" "$(du -sh "$d" 2>/dev/null | cut -f1)"
  done
  printf "%-46s %6s файлов  %s\n" "ПРОЕКТ (src+web+shots+assets)" \
    "$(find "$ROOT" -path "$ROOT/target" -prune -o -path "$ROOT/node_modules" -prune -o -type f -print | wc -l)" \
    "$(du -sh --exclude=target --exclude=node_modules "$ROOT" | cut -f1)"
}

show
if [ "${1:-}" = "--dry" ]; then exit 0; fi

echo
echo "== чистка =="
# 1. Кеш cargo: самый большой вклад. Удаляем только если нужен жёсткий слим;
#    при следующей сборке всё пересоберётся.
rm -rf "$ROOT/target"                && echo "удалён target/"
rm -rf "$ROOT/node_modules"          && echo "удалён node_modules/ (playwright вернётся через npm i playwright)"
rm -rf "$HOME_DIR/.cargo/registry"   && echo "удалён .cargo/registry"
rm -rf "$HOME_DIR/.rustup/toolchains" && echo "удалён .rustup/toolchains (Rust ставится заново rustup-init)"
rm -rf "$HOME_DIR/.cache/ms-playwright" && echo "удалён .cache/ms-playwright"
rm -rf "$HOME_DIR/.npm/_cacache"     && echo "удалён .npm/_cacache"

echo
show
echo
echo "Готовый веб-билд остался: web/index.html + web/pkg/*.wasm — его можно"
echo "раздавать как есть: (cd web && python3 -m http.server 8080)"
