#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p .local/uv-dist src-tauri/runtime-resources
archive=.local/uv-dist/uv-aarch64-apple-darwin.tar.gz
sha=e419bf07533bdbf48795fc793601c834dd79db57a8c49ce8e25cfe3a8639958d
if ! [ -f "$archive" ]; then
  curl -fLsS --retry 3 'https://github.com/astral-sh/uv/releases/download/0.13.10/uv-aarch64-apple-darwin.tar.gz' -o "$archive.part"
  printf '%s  %s\n' "$sha" "$archive.part" | shasum -c -a 256
  mv "$archive.part" "$archive"
fi
printf '%s  %s\n' "$sha" "$archive" | shasum -c -a 256
tar -xzf "$archive" -C .local/uv-dist uv-aarch64-apple-darwin/uv
install -m 755 .local/uv-dist/uv-aarch64-apple-darwin/uv src-tauri/runtime-resources/uv
src-tauri/runtime-resources/uv --version
