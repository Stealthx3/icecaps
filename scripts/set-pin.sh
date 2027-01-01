#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# set-pin.sh LIBRARY VERSION — moves one library's pin (audiocaps, displaycaps or inputcaps) to its tag
# vVERSION everywhere it is written: Cargo.toml, fuzz/Cargo.toml, LIBRARIES, scripts/vendor-deps.sh (with
# the tag's commit, read from GitHub), the consumer guide and the release notes of the version in
# Cargo.toml. Then vendors the header from the local checkout, which must have the tag (or
# from ICECAPS_DEPS, see vendor-deps.sh).
# Left to do afterwards: Cargo.lock in the lab (`cargo update -w`), the gates, and reading the library's
# own changelog for answers that change.
set -euo pipefail
cd "$(dirname "$0")/.."
lib="${1:-}"; new="${2:-}"
case "$lib" in audiocaps) name=AudioCaps ;; displaycaps) name=DisplayCaps ;; inputcaps) name=InputCaps ;;
  *) echo "usage: set-pin.sh audiocaps|displaycaps|inputcaps VERSION" >&2; exit 2 ;; esac
[[ "$new" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "set-pin: '$new' is not x.y.z" >&2; exit 2; }
old="$(sed -n "s/^$lib-ffi = .*tag = \"v\([^\"]*\)\".*/\1/p" Cargo.toml)"
[ -n "$old" ] || { echo "set-pin: no $lib pin in Cargo.toml" >&2; exit 1; }
# An annotated tag's commit is its peeled line (^{}).
refs="$(git ls-remote "https://github.com/Stealthx3/$lib.git" "refs/tags/v$new" "refs/tags/v$new^{}")"
commit="$(awk '{print $1}' <<< "$refs" | tail -1)"
[[ "$commit" =~ ^[0-9a-f]{40}$ ]] || { echo "set-pin: $lib has no tag v$new on GitHub" >&2; exit 1; }
o="${old//./\\.}"
sed -i "s|\(Stealthx3/$lib\", tag = \"v\)$o\"|\1$new\"|" Cargo.toml fuzz/Cargo.toml
sed -i "s|(\"$lib\", \"$o\")|(\"$lib\", \"$new\")|" crates/icecaps-ffi/src/lib.rs
sed -i "s|$lib v$o [0-9a-f]\{40\}|$lib v$new $commit|" scripts/vendor-deps.sh
files=(docs/consumers.md)
notes="docs/release-notes/v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1).md"
[ ! -f "$notes" ] || files+=("$notes")
sed -i "/^Inside: /,/^\$/ s|$name $o|$name $new|" "${files[@]}"
echo "set-pin: $name $old -> $new ($commit)"
bash scripts/vendor-deps.sh > /dev/null && bash scripts/vendor-deps.sh --check
echo "set-pin: still $name $old in:"; git grep -n -F "$name $old" -- docs/migrating.md docs/RELEASE-1.0.md docs/PLAN.md packaging crates README.md || echo "  nowhere"
