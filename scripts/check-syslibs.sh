#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# check-syslibs.sh — IceCaps opens libpipewire, libpulse, libasound and libxcb itself when it is loaded, if they
# are there, instead of linking them (crates/icecaps-ffi/syslibs). This checks that
#   - the list of functions is exactly what the linked library imports, versions included, and each failure answer fits its function;
#   - every stand-in reaches its own function with its arguments, also when eight threads start at once, before
#     IceCaps' constructor, and when a later library has other default versions; a library that is missing or too old gives failure answers only (against imitations, in an empty container);
#   - with the real libraries the answers are those of a build that links them, with each one missing IceCaps
#     still loads and only that part is unknown, watching works, an app that links the same libraries keeps its
#     own, valgrind finds no invalid access, eight first probes at once don't damage memory, and an X server that
#     hangs up doesn't end the app (tests/container.sh).
# Needs podman, a C and C++ compiler and the four -dev packages: CI, or the lab's main guest. Leaves the normal portable
# build in target/portable.
set -euo pipefail
cd "$(dirname "$0")/.."
S=crates/icecaps-ffi/syslibs; T="$S/tests"; W="$PWD/target/syslibs"; img=docker.io/library/ubuntu:24.04
rm -rf "$W"; mkdir -p "$W"/{there,old,old-list,newer,mixed,mixed-list}
say() { echo "== $*"; }

say "the answers fit the functions' types"
g++ -std=c++20 -fsyntax-only -Wall -Wno-pedantic "$T/types.cpp" $(pkg-config --cflags libpipewire-0.3)
echo "  $(grep -cE '^(PW|ALSA|PULSE|XCB)\(' "$S/functions.h") functions"

say "the stand-ins against imitations, in a container without the real libraries"
# An old library lacks one function: the last of each in the list.
for l in PW ALSA PULSE XCB; do awk -v l="$l(" 'index($0, l) == 1 {last = NR} {line[NR] = $0} END {print last}' "$S/functions.h"; done > "$W/last"
sed "$(sed 's/$/d/' "$W/last")" "$S/functions.h" > "$W/old-list/functions.h"
for x in PW:libpipewire-0.3.so.0 ALSA:libasound.so.2 PULSE:libpulse.so.0 XCB:libxcb.so.1; do
  cc -shared -fPIC -O1 -w "-DONLY_${x%%:*}" -I"$S" "$T/imitation.c" -o "$W/there/${x#*:}"
  cc -shared -fPIC -O1 -w "-DONLY_${x%%:*}" -I"$W/old-list" "$T/imitation.c" -o "$W/old/${x#*:}"
done
# A later release: the versions IceCaps was linked for are still there, but no longer the default.
cp "$W"/there/* "$W/newer/"
echo 'ALSA_0.9 { }; ALSA_0.9.0rc4 { }; PULSE_0 { }; LATER { };' > "$W/versions.map"
for x in ALSA:libasound.so.2 PULSE:libpulse.so.0; do
  cc -shared -fPIC -O1 -w -DNEWER "-DONLY_${x%%:*}" -I"$S" "$T/imitation.c" "-Wl,--version-script=$W/versions.map" -o "$W/newer/${x#*:}"
done
# The same, but one function of each no longer has the version IceCaps was linked for.
cp "$W"/there/* "$W/mixed/"
echo 'ALSA_0.9 { }; ALSA_0.9.0rc4 { }; PULSE_0 { }; OTHER { }; LATER { };' > "$W/mixed.map"
awk '/^(ALSA|PULSE)\(/ {lib = substr($0, 1, 4); if (!(lib in done)) {done[lib]; sub(/"[^"]*"/, "\"OTHER\"")}} {print}' "$S/functions.h" > "$W/mixed-list/functions.h"
for x in ALSA:libasound.so.2 PULSE:libpulse.so.0; do
  cc -shared -fPIC -O1 -w -DNEWER "-DONLY_${x%%:*}" -I"$W/mixed-list" "$T/imitation.c" "-Wl,--version-script=$W/mixed.map" -o "$W/mixed/${x#*:}"
done
for v in "plain:-O2" "address:-O1 -g -fsanitize=address,undefined -static-libasan -static-libubsan" "thread:-O1 -g -fsanitize=thread -static-libtsan"; do
  # shellcheck disable=SC2086
  cc ${v#*:} -Wall -Wextra -Werror "$T/unit.c" "$S/syslibs.c" "$S/stand-ins.S" -pthread -o "$W/unit-${v%%:*}"
  # Without the constructor, so that the threads open the libraries: the way of a call that comes before it.
  # shellcheck disable=SC2086
  cc ${v#*:} -DICECAPS_SYSLIBS_TRACE -Wall -Wextra -Werror "$T/unit.c" "$S/syslibs.c" "$S/stand-ins.S" -pthread -o "$W/unit-${v%%:*}-first-call"
done
podman run --rm -v "$W:/w:ro" "$img" bash -c '
  set -u; bad=0; names=(libpipewire-0.3.so.0 libasound.so.2 libpulse.so.0 libxcb.so.1)
  one() { # what, folder, which are there (four of there|missing)
    for v in {plain,address,thread}{,-first-call}; do
      runs=1; [ $v = plain-first-call ] && runs=50
      for _ in $(seq $runs); do LD_LIBRARY_PATH="$2" /w/unit-$v "${@:3}" > /tmp/o 2>&1 || { echo "  $1 ($v): FAIL"; head -20 /tmp/o; bad=1; break; }; done
    done; echo "  $1: done"; }
  one "all there" /w/there there there there there
  one "all there, later releases" /w/newer there there there there
  one "one function of ALSA and PulseAudio in another version only" /w/mixed there missing missing there
  one "all missing" /nowhere missing missing missing missing
  one "all too old" /w/old missing missing missing missing
  for k in 0 1 2 3; do
    s=(there there there there); s[k]=missing
    rm -rf /tmp/l; cp -r /w/there /tmp/l; rm "/tmp/l/${names[k]}"; one "without ${names[k]}" /tmp/l "${s[@]}"
    cp "/w/old/${names[k]}" /tmp/l/; one "with an old ${names[k]}" /tmp/l "${s[@]}"
  done
  exit $bad'

say "three builds: linked with the four libraries, tracing, and the normal one"
for v in linked trace ""; do
  ICECAPS_SYSLIBS="$v" bash scripts/build-portable.sh | tail -1 | cut -c1-60
  [ -z "$v" ] || { mkdir "$W/$v"; cp target/portable/{libicecaps.so.1,icecaps,needed-libs.txt} "$W/$v/"; }
done
mkdir "$W/normal"; cp target/portable/{libicecaps.so.1,icecaps,needed-libs.txt} "$W/normal/"

say "the list is what the three libraries use"
L=/usr/lib/x86_64-linux-gnu
nm -D --defined-only "$L"/{libpipewire-0.3.so.0,libasound.so.2,libpulse.so.0,libxcb.so.1} | awk 'NF == 3 {sub(/@.*/, "", $3); print $3}' | sort -u > "$W/offered"
nm -D --undefined-only "$W/linked/libicecaps.so.1" "$W/linked/icecaps" | awk 'NF == 2 {print $2}' | sort -u > "$W/imports"
sed 's/@.*//' "$W/imports" | sort -u | comm -12 - "$W/offered" > "$W/used"
sed -nE 's/^(PW|ALSA|PULSE|XCB)\((\w+), .*/\2/p' "$S/functions.h" | sort > "$W/listed"
diff "$W/listed" "$W/used" && echo "  the same $(wc -l < "$W/used") functions" || { echo "functions.h (<) isn't what is used (>)"; exit 1; }
sed -nE 's/^(ALSA|PULSE)\((\w+), \w+, "(.*)"\)$/\2@\3/p' "$S/functions.h" | sort > "$W/listed-versions"
grep -E '^(snd|pa)_\w+@' "$W/imports" | sed 's/@@/@/' | sort > "$W/used-versions"
diff "$W/listed-versions" "$W/used-versions" && echo "  $(wc -l < "$W/used-versions") of them in the same version" || { echo "functions.h (<) names other versions than linking binds (>)"; exit 1; }
for f in libicecaps.so.1 icecaps; do
  readelf -d "$W/normal/$f" | grep NEEDED | grep -E 'pipewire|pulse|asound|xcb' && { echo "$f is linked with them"; exit 1; }
  nm -D "$W/normal/$f" | grep -E ' (pw|snd|pa|xcb|icecaps_syslibs)_' && { echo "$f shows its stand-ins"; exit 1; }
done
cmp <(nm -D --defined-only "$W/linked/libicecaps.so.1" | awk '{print $3}') <(nm -D --defined-only "$W/normal/libicecaps.so.1" | awk '{print $3}') || { echo "other exports than the linked build's"; exit 1; }
echo "  nothing linked, nothing shown, the same exports"
diff "$W/linked/needed-libs.txt" "$W/normal/needed-libs.txt" || { echo "a snap would bring other libraries (>) than with a linked build (<)"; exit 1; }
echo "  the same libraries for a snap to bring"

say "with the real libraries, in a container"
cc -O1 -g -Wall -Wextra -Iinclude "$T/live.c" "$W/normal/libicecaps.so.1" -pthread -ldl -o "$W/live"
cc -shared -fPIC -O1 -Wall -Wextra "$T/slow.c" -o "$W/slow.so"
cc -O1 -g -Wall -Wextra "$T/open.c" -ldl -o "$W/open"
cc -O1 -g -Wall -Wextra "$T/x11.c" -lxcb -pthread -o "$W/x11"
cc -shared -fPIC -O1 -Wall -Wextra -DPRELOAD "$T/x11.c" -ldl -o "$W/x11.so"
cc -shared -fPIC -O1 -Wall -Wextra -Iinclude "$T/early.c" "$W/normal/libicecaps.so.1" -o "$W/early.so"
# shellcheck disable=SC2046
cc -O1 -Wall -Iinclude -I"$S" $(pkg-config --cflags libpipewire-0.3) "$T/app.c" "$W/normal/libicecaps.so.1" -Wl,--no-as-needed \
  -lpipewire-0.3 -lasound -lpulse -lxcb -ldl -o "$W/app"
cp "$S/functions.h" "$W/"
dev=(); [ ! -d /dev/snd ] || dev=(--device /dev/snd --security-opt unmask=/proc/asound)
podman run --rm "${dev[@]}" -v "$W:/w:ro" -v "$PWD/$T:/tests:ro" "$img" bash /tests/container.sh
echo "syslibs: PASS"
