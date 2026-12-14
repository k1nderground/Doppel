#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p reports/stage0
for bundle in simswap ghost; do
  for provider in cpu coreml; do
    echo "=== $bundle $provider ==="
    log="reports/stage0/$bundle-$provider.log"
    if ! PYTHONPATH=. .venv/bin/python -m scripts.stage0_benchmark --bundle "$bundle" --provider "$provider" >"$log" 2>&1; then
      printf 'Failed; see %s\n' "$log" >&2
      tail -20 "$log" >&2
    else
      cat "$log"
    fi
  done
done
