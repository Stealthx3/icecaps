#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# Adapted from DisplayCaps v1.1.0 (commit b69e0c2) scripts/package-release.sh: IceCaps' names, its
# four headers and a combined fixture.
# Packages the archive from the portable build (scripts/build-portable.sh), in the layout of
# DisplayCaps' and InputCaps' releases (bin/, lib/, include/, share/), then checks it from a clean
# directory: the CLI names the version, the soname, the exports are exactly the headers' functions,
# and the C example builds against the shipped headers and library and runs on a combined fixture. Last, in an
# empty container: the packaged files load and probe without the sound and X11 libraries, then with them.
# The version is ICECAPS_VERSION when set (a preview: .github/workflows/preview.yml), else Cargo's.
# Output: target/dist/icecaps-<version>-linux-x86_64.tar.gz and its .sha256.
# Lab guest or the preview workflow's runner, after scripts/build-portable.sh with the same ICECAPS_VERSION.
set -euo pipefail
cd "$(dirname "$0")/.."
version="${ICECAPS_VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)}"
name="icecaps-$version-linux-x86_64"
P=target/portable
D="target/dist/$name"
[ -x "$P/icecaps" ] && [ -f "$P/libicecaps.so.1" ] || { echo "run scripts/build-portable.sh first" >&2; exit 1; }
rm -rf target/dist; mkdir -p "$D"/{bin,lib,include,share/icecaps,share/doc/icecaps}

install -m755 "$P/icecaps" "$D/bin/"
install -m755 "$P/libicecaps.so.1" "$D/lib/"
ln -s libicecaps.so.1 "$D/lib/libicecaps.so"
install -m644 include/icecaps.h include/audiocaps.h include/displaycaps.h include/inputcaps.h "$D/include/"
cp -r schema "$D/share/icecaps/"
cp LICENSE NOTICE README.md docs/CHANGELOG.md docs/consumers.md docs/migrating.md "$D/share/doc/icecaps/"
cp -r examples packaging "$D/share/doc/icecaps/"
git rev-parse HEAD > "$D/share/doc/icecaps/COMMIT" 2>/dev/null || true
strip --strip-unneeded "$D/bin/icecaps" "$D/lib/libicecaps.so.1"

tar -C target/dist --owner=0 --group=0 --sort=name --mode="u+rwX,go+rX,go-w" -czf "target/dist/$name.tar.gz" "$name"
(cd target/dist && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")

# Check the archive from scratch.
T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
tar -C "$T" -xzf "target/dist/$name.tar.gz"
R="$T/$name"
fail=0
v="$("$R/bin/icecaps" --version | head -1)"
[[ "$v" == "icecaps $version "* ]] && echo "cli version: $v" || { echo "cli version FAIL: $v"; fail=1; }
soname="$(readelf -d "$R/lib/libicecaps.so.1" | sed -n 's/.*SONAME.*\[\(.*\)\]/\1/p')"
[ "$soname" = libicecaps.so.1 ] && echo "soname: ok" || { echo "soname FAIL: $soname"; fail=1; }
for h in audiocaps:ac displaycaps:dc inputcaps:inc icecaps:icecaps; do
  grep -oE "\b${h#*:}_[a-z_0-9]+\(" "$R/include/${h%%:*}.h" | tr -d '('
done | sort -u > "$T/declared.txt"
nm -D --defined-only "$R/lib/libicecaps.so.1" | awk '$2 ~ /^[TDBRVW]$/ {print $3}' | sort > "$T/exports.txt"
cmp -s "$T/declared.txt" "$T/exports.txt" && echo "exports: exactly the headers' $(wc -l < "$T/exports.txt") functions" \
  || { echo "exports FAIL:"; diff "$T/declared.txt" "$T/exports.txt" | head; fail=1; }
# It must load on a system without these: it opens them itself (crates/icecaps-ffi/syslibs).
for f in lib/libicecaps.so.1 bin/icecaps; do
  n="$(readelf -d "$R/$f" | grep NEEDED | grep -cE 'libpipewire|libpulse|libasound|libxcb' || true)"
  [ "$n" = 0 ] && echo "$f: needs no sound or X11 library to load" || { echo "$f FAIL: linked with $n sound or X11 libraries"; fail=1; }
done
cc -std=c11 -Wall -Werror -I"$R/include" examples/c/probe.c -L"$R/lib" -licecaps -o "$T/probe"
if LD_LIBRARY_PATH="$R/lib" "$T/probe" tests/fixtures/scenarios/desk > "$T/shipped.txt"; then
  echo "C example on the desk fixture: ok ($(wc -l < "$T/shipped.txt") lines)"
else
  echo "C example FAIL"; fail=1
fi
LD_LIBRARY_PATH="$R/lib" "$R/bin/icecaps" replay tests/fixtures/scenarios/desk \
  | grep -q "\"icecaps\":\"$version\"" && echo "replay names the version: ok" || { echo "replay version FAIL"; fail=1; }
S=crates/icecaps-ffi/syslibs; mkdir -p "$T/w/normal"; cp -L "$R/lib/libicecaps.so.1" "$R/bin/icecaps" "$T/w/normal/"
cc -O1 -Wall -Wextra -I"$R/include" "$S/tests/live.c" "$T/w/normal/libicecaps.so.1" -pthread -ldl -o "$T/w/live"
podman run --rm --network=host -v "$T/w:/w:ro" -v "$PWD/$S/tests:/tests:ro" docker.io/library/ubuntu:24.04 bash /tests/container.sh archive || fail=1
echo "files: $(find "$R" -type f | wc -l); size: $(du -h "target/dist/$name.tar.gz" | cut -f1); $(cat "target/dist/$name.tar.gz.sha256")"
[ "$fail" = 0 ] && echo "package: PASS" || { echo "package: FAIL"; exit 1; }
