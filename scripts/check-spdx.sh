#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# check-spdx.sh — every source, script and build file in git names its licence in its first five
# lines: LGPL-2.1-or-later, like the whole repository (LICENSE). Read-only; runs in CI and anywhere.
# Not checked: data and fixtures (tests/fixtures, parity), JSON (no comments), Cargo.lock (generated),
# prose, the standards copied into docs/standards, and icesuite-devkit's launchers (its own files under
# its own licence, copied here unchanged; they say "icesuite-devkit shim" and are listed below).
set -euo pipefail
cd "$(dirname "$0")/.."
want='SPDX-License-Identifier: LGPL-2.1-or-later'
n=0; bad=0; shims=0
while IFS= read -r -d '' f; do
  case "$f" in scripts/lab.sh|scripts/phone-alerts.mjs|scripts/pii-scan.mjs|scripts/progress.mjs|scripts/repo-check.mjs)
    head -n 2 -- "$f" | grep -qF 'icesuite-devkit shim' && { shims=$((shims + 1)); continue; } ;;
  esac
  n=$((n + 1))
  head -n 5 -- "$f" | grep -qF -- "$want" || { echo "spdx: $f has no '$want' in its first five lines" >&2; bad=$((bad + 1)); }
done < <(git ls-files -z -- '*.rs' '*.sh' '*.py' '*.mjs' '*.c' '*.h' '*.S' '*.cpp' '*.cs' '*.csproj' '*.toml' '*.yml' '*.yaml' \
           ':!tests/fixtures' ':!parity' ':!docs/standards')
[ "$n" -gt 0 ] || { echo "spdx: no files found (run it in a git checkout)" >&2; exit 1; }
echo "spdx: $n files checked, $bad without the header; $shims icesuite-devkit launchers left out"
[ "$bad" = 0 ]
