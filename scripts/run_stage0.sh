#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p reports/stage0
bundles=("$@")
if [ "${#bundles[@]}" -eq 0 ]; then bundles=(simswap ghost); fi
for bundle in "${bundles[@]}"; do
  case "$bundle" in simswap|ghost) ;; *) echo "Invalid bundle" >&2; exit 2;; esac
  for provider in cpu coreml; do
    prefix="reports/stage0/$bundle-$provider"
    if [ -s "$prefix.json" ]; then echo "Already measured: $bundle $provider"; continue; fi
    lock="$prefix.lock"
    until mkdir "$lock" 2>/dev/null; do
      if [ -s "$prefix.json" ]; then break; fi
      sleep 5
    done
    if [ -s "$prefix.json" ]; then rmdir "$lock" 2>/dev/null || true; continue; fi
    echo "$$" > "$lock/pid"
    echo "=== $bundle $provider ==="
    log="$prefix.log"
    if ! PYTHONPATH=. .venv/bin/python -m scripts.stage0_benchmark --bundle "$bundle" --provider "$provider" >"$log" 2>&1; then
      printf 'Failed; see %s\n' "$log" >&2
      tail -20 "$log" >&2
    else
      cat "$log"
    fi
    rm -f "$lock/pid"
    rmdir "$lock"
  done
done
