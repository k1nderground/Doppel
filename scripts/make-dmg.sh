#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
app="${1:-src-tauri/target/release/bundle/macos/Doppel.app}"
output="${2:-dist-macos/Doppel-1.0.0-macos-arm64.dmg}"
test -d "$app" && test -f LICENSE
test ! -e "$output"
codesign --verify --deep --strict "$app"
version=$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' "$app/Contents/Info.plist")
mkdir -p "$(dirname "$output")" .local
stage=$(mktemp -d "$PWD/.local/dmg.XXXXXXXX")
mountpoint=""
cleanup() {
  if [ -n "$mountpoint" ]; then
    hdiutil detach "$mountpoint" >/dev/null 2>&1 || true
    rmdir "$mountpoint" 2>/dev/null || true
  fi
  rm -rf "$stage"
}
trap cleanup EXIT
ditto "$app" "$stage/Doppel.app"
ln -s /Applications "$stage/Applications"
cp LICENSE "$stage/LICENSE.txt"
cp THIRD_PARTY_NOTICES.txt "$stage/Third-party notices.txt"
hdiutil create -volname "Doppel $version" -srcfolder "$stage" -fs HFS+ -format UDZO -imagekey zlib-level=9 "$output"
hdiutil verify "$output"
mountpoint=$(mktemp -d "$PWD/.local/dmg-mounted.XXXXXXXX")
hdiutil attach "$output" -readonly -nobrowse -mountpoint "$mountpoint"
test -d "$mountpoint/Doppel.app"
test "$(readlink "$mountpoint/Applications")" = /Applications
cmp LICENSE "$mountpoint/LICENSE.txt"
cmp THIRD_PARTY_NOTICES.txt "$mountpoint/Third-party notices.txt"
codesign --verify --deep --strict --verbose=2 "$mountpoint/Doppel.app"
file "$mountpoint/Doppel.app/Contents/MacOS/doppel"
hdiutil detach "$mountpoint"
rmdir "$mountpoint"
mountpoint=""
