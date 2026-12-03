#!/usr/bin/env bash
# Always let Cargo check freshness; do not silently run an outdated binary.
set -euo pipefail
cd "$(dirname "$0")"
exec cargo run --locked --release -p deep-vein-bevy -- "$@"
