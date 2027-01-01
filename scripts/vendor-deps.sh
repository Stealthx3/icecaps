#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# vendor-deps.sh — what the bundle takes from the three libraries' local checkouts, at their pinned
# tags, with git only (git archive / git show; no checkout, nothing in those repositories changes).
# Runs on the host, where the sibling checkouts are.
#   - include/audiocaps.h, include/displaycaps.h, include/inputcaps.h: the libraries' headers, verbatim
# (Cargo takes the libraries' code from their tags on GitHub.)
# Usage: scripts/vendor-deps.sh [--check] [<dir holding the checkouts>]   (default: the parent folder,
# or ICECAPS_DEPS: fresh clones, when a checkout there lacks the tag; those are other sessions' to fetch)
set -euo pipefail
cd "$(dirname "$0")/.."
check=0; [ "${1:-}" = --check ] && { check=1; shift; }
ROOT="${1:-${ICECAPS_DEPS:-..}}"
# repo tag commit (keep in step with Cargo.toml and docs/DECISIONS.md)
PINS="audiocaps v1.1.6 81881ff08d715cb4a347b7ba1f3f05c424b88e30
displaycaps v1.1.1 b51667c1bbe6525808ceb85e9d058d9c889567ba
inputcaps v1.1.2 46a07460421c2643779cc85cdf6154aa1c040c23"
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
