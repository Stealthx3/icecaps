#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# vendor-deps.sh — what the bundle takes from the three libraries' local checkouts, at their pinned
# tags, with git only (git archive / git show; no checkout, nothing in those repositories changes).
# Runs on the host, where the sibling checkouts are.
#   - include/audiocaps.h, include/displaycaps.h, include/inputcaps.h: the libraries' headers, verbatim
# (Cargo takes the libraries' code from their tags on GitHub.)
# Usage: scripts/vendor-deps.sh [--check] [<dir holding the checkouts>]   (default: the parent folder)
set -euo pipefail
cd "$(dirname "$0")/.."
check=0; [ "${1:-}" = --check ] && { check=1; shift; }
ROOT="${1:-..}"
# repo tag commit (keep in step with Cargo.toml and docs/DECISIONS.md)
PINS="audiocaps v1.1.4 bd7270c220be5003b64f2a4c1c9b3bbca6484f15
displaycaps v1.1.0 b69e0c23ddc9f65ca66fb1e43fb437f20193386e
inputcaps v1.1.1 3834794478cf8437f2a103da0ee11fcedfed7ad3"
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
exit "$bad"
