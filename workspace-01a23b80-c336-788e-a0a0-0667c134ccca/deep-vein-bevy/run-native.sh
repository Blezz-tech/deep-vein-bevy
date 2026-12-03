#!/usr/bin/env bash
# Native (desktop) launch of Deep Vein Logistics.
set -euo pipefail
cd "$(dirname "$0")"

# Some minimal Linux images ship libxkbcommon without the X11 plugin; point the
# loader at the bundled copies if they are present.
if [ -d /home/user/native-libs/usr/lib/x86_64-linux-gnu ]; then
  export LD_LIBRARY_PATH="/home/user/native-libs/usr/lib/x86_64-linux-gnu:${LD_LIBRARY_PATH:-}"
fi
if [ ! -x target/release/deep-vein-logistics ]; then
  cargo build --release
fi
exec ./target/release/deep-vein-logistics "$@"
