#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [ "$(uname -m)" != arm64 ] || [ "$(uname -s)" != Darwin ]; then
  echo "This build script targets Apple Silicon macOS." >&2; exit 1
fi
if [ -x "$PWD/.local/cargo/bin/cargo" ]; then
  export CARGO_HOME="$PWD/.local/cargo" RUSTUP_HOME="$PWD/.local/rustup" PATH="$PWD/.local/cargo/bin:$PATH"
fi
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-3}"
args=()
if [ "${DOPPEL_SIGNED_BUILD:-0}" = 1 ]; then
  : "${TAURI_SIGNING_PRIVATE_KEY:?Provide the updater signing key or its file path}"
  args+=(--config src-tauri/tauri.signed.conf.json)
fi
npm run tauri -- build --bundles app "${args[@]}"
