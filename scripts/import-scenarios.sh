#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# import-scenarios.sh — turns the captures scripts/capture-scenarios.sh brought back (build/captures/)
# into combined fixtures: tests/fixtures/scenarios/<scenario>/{audio,display,input}, each imported
# and checked by its own library's commands (import, check-redaction). Lab guest only:
#   icesuite lab put build/captures /home/lab/src/build && icesuite lab run 'bash scripts/import-scenarios.sh'
set -euo pipefail
cd "$(dirname "$0")/.."
bin=build/capture-bin
declare -A PART=([audiocaps]=audio [displaycaps]=display [inputcaps]=input)
for d in build/captures/*/; do
  sc="$(basename "$d")"
  for L in audiocaps displaycaps inputcaps; do
    tar="$(find "$d$L" -name '*.tar.gz' | head -1)"
    [ -n "$tar" ] || { echo "import: $sc: no $L capture" >&2; cat "$d$L.log" >&2 || true; exit 1; }
    dst="tests/fixtures/scenarios/$sc/${PART[$L]}"
    rm -rf "$dst"; mkdir -p "$(dirname "$dst")"
    "$bin/$L" import "$tar" "$dst" >/dev/null
    "$bin/$L" check-redaction "$dst" >/dev/null && echo "import: $sc/${PART[$L]} ok (redaction checked)" \
      || { echo "import: $sc/${PART[$L]}: redaction check failed" >&2; exit 1; }
  done
done
