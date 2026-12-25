#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# vendor-deps.sh — what the bundle takes from the three libraries' local checkouts, at their pinned
# tags, with git only (git archive / git show; no checkout, nothing in those repositories changes).
# Runs on the host, where the sibling checkouts are.
#   - include/audiocaps.h, include/displaycaps.h, include/inputcaps.h: the libraries' headers, verbatim
#   - build/deps/inputcaps-v1.0.0: InputCaps' source at v1.0.0 (no public repository yet; the lab
#     receives it with `icesuite lab put build/deps /home/lab/src/build`)
# Usage: scripts/vendor-deps.sh [--check] [<dir holding the checkouts>]   (default: the parent folder)
set -euo pipefail
cd "$(dirname "$0")/.."
check=0; [ "${1:-}" = --check ] && { check=1; shift; }
ROOT="${1:-..}"
# repo tag commit (keep in step with Cargo.toml and docs/DECISIONS.md)
PINS="audiocaps v1.1.3 e9dfe6d367de2b50885a54f50a55bdca457dc406
displaycaps v1.0.0 287b95382fe6f59a9a9dfd2a3921c4b2c2eac928
inputcaps v1.0.0 34edfa14832a86d47cb247cc63f55cef6f44bd6f"
bad=0
while read -r repo tag commit; do
  have="$(git -C "$ROOT/$repo" rev-parse "$tag^{commit}")"
  [ "$have" = "$commit" ] || { echo "vendor: $repo $tag is $have, not $commit" >&2; exit 1; }
  if [ "$check" = 1 ]; then
    if git -C "$ROOT/$repo" show "$commit:include/$repo.h" | cmp -s - "include/$repo.h"; then
      echo "vendor: include/$repo.h = $repo $tag"
    else
      echo "vendor: include/$repo.h differs from $repo $tag" >&2; bad=1
    fi
  else
    mkdir -p include
    git -C "$ROOT/$repo" show "$commit:include/$repo.h" > "include/$repo.h"
    echo "vendor: include/$repo.h <- $repo $tag"
  fi
done <<< "$PINS"
if [ "$check" = 0 ]; then
  d=build/deps/inputcaps-v1.0.0
  rm -rf "$d"; mkdir -p "$d"
  git -C "$ROOT/inputcaps" archive 34edfa14832a86d47cb247cc63f55cef6f44bd6f | tar -x -C "$d"
  echo 34edfa14832a86d47cb247cc63f55cef6f44bd6f > "$d/.icecaps-pin"
  echo "vendor: $d <- inputcaps v1.0.0"
fi
exit "$bad"
