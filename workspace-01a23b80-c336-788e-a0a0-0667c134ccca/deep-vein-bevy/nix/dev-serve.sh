#!/usr/bin/env bash
# Локальный сервер предпросмотра (тот же, что в NixOS-сервисе).
#   ./nix/dev-serve.sh [порт]      по умолчанию 4173
# HOST=0.0.0.0 ./nix/dev-serve.sh  — доступ из локальной сети
set -euo pipefail
cd "$(dirname "$0")/.."
exec python3 web/serve.py "${1:-4173}"
