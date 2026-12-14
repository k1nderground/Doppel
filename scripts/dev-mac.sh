#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [ -x "$PWD/.local/cargo/bin/cargo" ]; then
  export CARGO_HOME="$PWD/.local/cargo" RUSTUP_HOME="$PWD/.local/rustup" PATH="$PWD/.local/cargo/bin:$PATH"
fi
exec npm run tauri -- dev --no-watch "$@"
