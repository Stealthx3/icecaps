#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# release-check.sh TAG — whether this checkout is what TAG says it is. Reads files only; release.yml
# runs it before building, and it can be run by hand before tagging.
#   - TAG is v<Cargo.toml's version>, a plain x.y.z
#   - docs/release-notes/TAG.md exists, names the three libraries' exact versions and has a "Known
#     limits" section
#   - docs/CHANGELOG.md has a dated section for the version, and nothing left under Unreleased
#   - the three libraries are pinned by tag, the same in Cargo.toml, LIBRARIES, vendor-deps.sh, the fuzz
#     workspace and the consumer guide (scripts/set-pin.sh moves them all)
set -euo pipefail
cd "$(dirname "$0")/.."
tag="${1:?usage: release-check.sh TAG}"
fail=0; bad() { echo "release-check: $*" >&2; fail=1; }
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
[ "$tag" = "v$version" ] || bad "the tag is $tag, but Cargo.toml says $version"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || bad "$version is not a plain x.y.z version"
notes="docs/release-notes/$tag.md"
[ -f "$notes" ] || bad "no $notes"
for l in AudioCaps DisplayCaps InputCaps; do
  k="${l,,}"
  v="$(sed -n "s/^$k-ffi = .*tag = \"v\([^\"]*\)\".*/\1/p" Cargo.toml)"
  [ -n "$v" ] || { bad "$l is not pinned by tag in Cargo.toml"; continue; }
  grep -qF "(\"$k\", \"$v\")" crates/icecaps-ffi/src/lib.rs || bad "LIBRARIES doesn't say $k $v"
  grep -qE "(^|\")$k v${v//./\\.} [0-9a-f]{40}" scripts/vendor-deps.sh || bad "vendor-deps.sh doesn't pin $k v$v to a commit"
  [ ! -f "$notes" ] || grep -qF "$l $v" "$notes" || bad "$notes doesn't name $l $v"
  grep -qF "$l $v" docs/consumers.md || bad "docs/consumers.md doesn't name $l $v"
  [ "$k" = inputcaps ] || grep -qF "$k\", tag = \"v$v\"" fuzz/Cargo.toml || bad "fuzz/Cargo.toml doesn't pin $k v$v"
done
[ ! -f "$notes" ] || grep -qiE '^#+ known limits' "$notes" || bad "$notes has no Known limits section"
grep -qE "^## \[${version//./\\.}\] - [0-9]{4}-[0-9]{2}-[0-9]{2}$" docs/CHANGELOG.md || bad "CHANGELOG.md has no dated section for $version"
left="$(awk '/^## \[Unreleased\]/ {on=1; next} /^## / {on=0} on && NF' docs/CHANGELOG.md | wc -l)"
[ "$left" = 0 ] || bad "CHANGELOG.md still has $left lines under Unreleased"
[ $fail = 0 ] && echo "release-check: $tag is consistent"
exit $fail
