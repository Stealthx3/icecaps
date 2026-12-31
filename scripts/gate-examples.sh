#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# Adapted from AudioCaps v1.1.3 scripts/gate-examples.sh (commit e9dfe6d).
# P2 gate: the bundle carries the three libraries unchanged.
#   1. libicecaps.so.1: soname; exports exactly the functions the four headers declare, and every function
#      the four headers declare; icecaps.h compiles on its own as C99 and C++11; the shipped
#      library headers equal those of the pinned checkouts.
#   2. Each library's own C, C++, Python and .NET examples, unchanged from its pinned tag, print
#      byte-identical output linked against the single library and against libicecaps, on that
#      library's example fixtures.
#   3. IceCaps' example (examples/) prints identical output in all four languages on combined
#      fixtures, and every part it checks is identical to the library's direct probe.
#   4. The icecaps CLI prints the same combined snapshot; errors name the library; valgrind clean.
# Lab guest only:  icesuite lab run 'bash scripts/gate-examples.sh'
set -euo pipefail
cd "$(dirname "$0")/.."
. ~/.cargo/env 2>/dev/null || true
out="target/examples-gate"; rm -rf "$out"; mkdir -p "$out"
fail=0; say() { printf '%-60s %s\n' "$1" "$2"; }
bad() { say "$1" "FAIL${2:+: $2}"; fail=1; }

cargo build --release -q -p icecaps-ffi -p icecaps-cli
lib="$PWD/target/release/libicecaps.so"
ln -sf libicecaps.so target/release/libicecaps.so.1

# The pinned checkouts (fixtures, examples, the single libraries).
meta="$(cargo metadata -q --format-version 1 --filter-platform x86_64-unknown-linux-gnu)"
checkout() { python3 -c 'import json,sys,os; m=json.load(sys.stdin); p=[x for x in m["packages"] if x["name"]==sys.argv[1]][0]; print(os.path.dirname(os.path.dirname(os.path.dirname(p["manifest_path"]))))' "$1" <<< "$meta"; }
declare -A CK=([audiocaps]="$(checkout audiocaps-ffi)" [displaycaps]="$(checkout displaycaps-ffi)" [inputcaps]="$(checkout inputcaps-ffi)")
declare -A PFX=([audiocaps]=ac [displaycaps]=dc [inputcaps]=inc)
declare -A FIX=([audiocaps]="htpc synthetic-hdmi-desktop synthetic-snap-jack" \
                [displaycaps]="workstation lab-gnome lab-plasma lab-plasma-x11 lab-sway" \
                [inputcaps]="lab-base lab-sim")

# 1. The library itself.
soname="$(readelf -d "$lib" | sed -n 's/.*SONAME.*\[\(.*\)\]/\1/p')"
[ "$soname" = libicecaps.so.1 ] && say soname "ok ($soname)" || bad soname "$soname"
nm -D --defined-only "$lib" | awk '$2 ~ /^[TDBRVW]$/ {print $3}' | sort > "$out/exports.txt"
for h in audiocaps displaycaps inputcaps icecaps; do
  p="${PFX[$h]:-icecaps}"
  grep -oE "\b${p}_[a-z_0-9]+\(" "include/$h.h" | tr -d '(' | sort -u > "$out/declared-$h.txt"
  missing="$(comm -23 "$out/declared-$h.txt" "$out/exports.txt")"
  [ -z "$missing" ] && say "every $h.h function exported ($(wc -l < "$out/declared-$h.txt"))" ok || bad "every $h.h function exported" "$missing"
done
# Exactly the headers' functions, nothing else (scripts/link-gcc.sh's version script).
sort -u "$out"/declared-*.txt > "$out/declared.txt"
extra="$(comm -13 "$out/declared.txt" "$out/exports.txt")"
[ -z "$extra" ] && say "exports exactly the headers' functions ($(wc -l < "$out/exports.txt"))" ok || bad "exports exactly the headers' functions" "extra: $(echo $extra | head -c 300)"
for h in audiocaps displaycaps inputcaps; do
  cmp -s "include/$h.h" "${CK[$h]}/include/$h.h" && say "include/$h.h = pinned checkout" ok || bad "include/$h.h = pinned checkout"
done
echo '#include "icecaps.h"' | cc -std=c99 -pedantic -Werror -Iinclude -x c -c - -o /dev/null \
  && echo '#include "icecaps.h"' | c++ -std=c++11 -pedantic -Werror -Iinclude -x c++ -c - -o /dev/null \
  && say "icecaps.h compiles alone (c99, c++11)" ok || bad "icecaps.h compiles alone"
have_cs=0; command -v mcs >/dev/null && command -v mono >/dev/null && have_cs=1

# 2. Each library's own examples, unchanged: single library vs libicecaps.
for L in audiocaps displaycaps inputcaps; do
  ck="${CK[$L]}"; single="$PWD/target/single/$L"
  cargo build --release -q --manifest-path "$ck/Cargo.toml" -p "$L-ffi" --target-dir "$single"
  ln -sf "lib$L.so" "$single/release/lib$L.so.1"
  as="$PWD/$out/as-icecaps/$L"; mkdir -p "$as"            # for .NET: lib$L.so -> libicecaps.so
  ln -sf "$lib" "$as/lib$L.so"; ln -sf "$lib" "$as/lib$L.so.1"
  e="$out/$L"; mkdir -p "$e"
  cc -std=c11 -w -I"$ck/include" "$ck/examples/c/probe.c" -L"$single/release" -l"$L" -o "$e/c-single"
  cc -std=c11 -w -Iinclude "$ck/examples/c/probe.c" -Ltarget/release -licecaps -o "$e/c-icecaps"
  c++ -std=c++17 -w -I"$ck/include" "$ck/examples/cpp/probe.cpp" -L"$single/release" -l"$L" -o "$e/cpp-single"
  c++ -std=c++17 -w -Iinclude "$ck/examples/cpp/probe.cpp" -Ltarget/release -licecaps -o "$e/cpp-icecaps"
  [ "$have_cs" = 1 ] && mcs -nologo -out:"$e/cs.exe" "$ck/examples/dotnet/Probe.cs"
  envvar="$(echo "$L" | tr a-z A-Z)_LIB"
  for fx in ${FIX[$L]}; do
    dir="$ck/tests/fixtures/$fx"
    for v in single icecaps; do
      if [ $v = single ]; then libdir="$single/release"; so="$single/release/lib$L.so"; csdir="$single/release"
      else libdir="$PWD/target/release"; so="$lib"; csdir="$as"; fi
      LD_LIBRARY_PATH="$libdir" "$e/c-$v" "$dir" > "$e/$fx.c.$v" 2>&1 || true
      LD_LIBRARY_PATH="$libdir" "$e/cpp-$v" "$dir" > "$e/$fx.cpp.$v" 2>&1 || true
      env LD_LIBRARY_PATH="$libdir" "$envvar=$so" python3 "$ck/examples/python/probe.py" "$dir" > "$e/$fx.py.$v" 2>&1 || true
      [ "$have_cs" = 1 ] && { LD_LIBRARY_PATH="$csdir" mono "$e/cs.exe" "$dir" > "$e/$fx.cs.$v" 2>&1 || true; }
    done
    langs="c cpp py"; [ "$have_cs" = 1 ] && langs="$langs cs"
    ok=1
    for l in $langs; do
      [ -s "$e/$fx.$l.single" ] || { bad "$L $fx $l: single library printed nothing"; ok=0; continue; }
      cmp -s "$e/$fx.$l.single" "$e/$fx.$l.icecaps" || { bad "$L $fx $l: single vs icecaps"; diff "$e/$fx.$l.single" "$e/$fx.$l.icecaps" | head -6; ok=0; }
    done
    [ $ok = 1 ] && say "$L example on $fx ($(wc -l < "$e/$fx.c.single") lines)" "identical through icecaps: $langs"
  done
done
[ "$have_cs" = 1 ] || bad ".NET examples" "no mcs/mono (scripts/provision.sh)"

# 3. IceCaps' own example on combined fixtures.
mk() { local d="$out/combined/$1"; mkdir -p "$d"
  [ -n "$2" ] && ln -sfn "${CK[audiocaps]}/tests/fixtures/$2" "$d/audio"
  case "$3" in
    audiocaps/*) ln -sfn "${CK[audiocaps]}/tests/fixtures/${3#audiocaps/}" "$d/display" ;;  # one machine, read by both
    ?*) ln -sfn "${CK[displaycaps]}/tests/fixtures/$3" "$d/display" ;;
  esac
  [ -n "$4" ] && ln -sfn "${CK[inputcaps]}/tests/fixtures/$4" "$d/input"; echo "$d"; }
cc -std=c11 -Wall -Wextra -Werror -Iinclude examples/c/probe.c -Ltarget/release -licecaps -o "$out/probe-c"
c++ -std=c++17 -Wall -Wextra -Werror -Iinclude examples/cpp/probe.cpp -Ltarget/release -licecaps -o "$out/probe-cpp"
[ "$have_cs" = 1 ] && mcs -nologo -out:"$out/probe-cs.exe" examples/dotnet/Probe.cs
export LD_LIBRARY_PATH="$PWD/target/release"
for spec in "living:htpc:workstation:lab-sim:3" "desk:synthetic-hdmi-desktop:lab-gnome:lab-base:3" "display-only::workstation::1" \
            "one-tv:htpc:audiocaps/htpc::2" \
            "two-same-model:synthetic-hdmi-two-same-model:audiocaps/synthetic-hdmi-two-same-model::2"; do
  IFS=: read -r name a d i parts <<< "$spec"
  dir="$(mk "$name" "$a" "$d" "$i")"
  "$out/probe-c" "$dir" > "$out/$name.c.txt"
  "$out/probe-cpp" "$dir" > "$out/$name.cpp.txt"
  ICECAPS_LIB="$lib" python3 examples/python/probe.py "$dir" > "$out/$name.py.txt"
  langs="c cpp py"
  [ "$have_cs" = 1 ] && { mono "$out/probe-cs.exe" "$dir" > "$out/$name.cs.txt"; langs="$langs cs"; }
  ok=1
  for l in $langs; do cmp -s "$out/$name.c.txt" "$out/$name.$l.txt" || { bad "icecaps example $name: $l vs c"; diff "$out/$name.c.txt" "$out/$name.$l.txt" | head -6; ok=0; }; done
  same="$(grep -c 'pass-through identical' "$out/$name.c.txt" || true)"
  [ "$same" = "$parts" ] && ! grep -q DIFFERENT "$out/$name.c.txt" || { bad "icecaps example $name: parts identical to direct probes" "$same of $parts"; ok=0; }
  # The CLI prints the same combined snapshot.
  target/release/icecaps replay "$dir" --options '{"audio":{"deadline_ms":0},"display":{"deadline_ms":0},"input":{"deadline_ms":0}}' > "$out/$name.cli.json"
  want="$(sed -n 's/^combined_bytes //p' "$out/$name.c.txt")"
  have="$(( $(wc -c < "$out/$name.cli.json") - 1 ))"
  [ "$want" = "$have" ] || { bad "icecaps replay $name" "$have bytes, example saw $want"; ok=0; }
  python3 - "$out/$name.cli.json" schema/icecaps-snapshot-v1.schema.json <<'PY' || { bad "icecaps replay $name: schema"; ok=0; }
import json, sys
doc, schema = json.load(open(sys.argv[1])), json.load(open(sys.argv[2]))
try:
    import jsonschema
    jsonschema.validate(doc, schema)
except ImportError:
    assert set(doc) == set(schema["required"]), sorted(doc)
    assert doc["schema"] == "icecaps-snapshot-v1" and isinstance(doc["links"], list)
PY
  [ $ok = 1 ] && say "icecaps example on $name ($parts parts)" "identical: $langs; parts = direct; CLI and schema ok"
done
# Choosing a display: one TV is linked, so no id is needed; of two alike, the app names one.
grep -q '^film on .* and its linked display: ' "$out/one-tv.c.txt" \
  && ! grep -q 'its linked display' "$out/two-same-model.c.txt" \
  && [ "$(grep -cE '^film on .* and card0-HDMI-A-[12]: (yes|no|unknown)$' "$out/two-same-model.c.txt")" = 2 ] \
  && say "can_play: the linked display, or a chosen one" ok || bad "can_play: the linked display, or a chosen one" "$(grep -h '^film' "$out/one-tv.c.txt" "$out/two-same-model.c.txt" | head -6)"
target/release/icecaps --version > "$out/version.txt"
# The versions Cargo.toml pins.
named=1
for l in audiocaps displaycaps inputcaps; do
  v="$(sed -n "s/^$l-ffi = .*tag = \"v\([^\"]*\)\".*/\1/p" Cargo.toml)"
  [ -n "$v" ] && grep -qxF "  $l $v" "$out/version.txt" || named=0
done
[ "$named" = 1 ] \
  && say "icecaps --version names the libraries" ok || bad "icecaps --version"

# 4. Errors come back through icecaps_last_error, naming the library; valgrind.
cat > "$out/errors.c" <<'C'
#include <stdio.h>
#include <string.h>
#include "icecaps.h"
int main(int argc, char **argv) {
    int bad = 0;
    (void)argc;
    if (icecaps_context_new_fixture("/nonexistent") || !strstr(icecaps_last_error(), "no audio")) bad |= 1;
    icecaps_context *c = icecaps_context_new_fixture(argv[1]);
    if (!c) return 99;
    if (icecaps_probe(c, "[1]", NULL) || strncmp(icecaps_last_error(), "scope:", 6)) bad |= 2;
    if (icecaps_probe(c, "{\"video\":{}}", NULL) || !strstr(icecaps_last_error(), "unknown section")) bad |= 4;
    if (icecaps_probe(c, NULL, "{\"audio\":{\"nope\":1}}") || strncmp(icecaps_last_error(), "audiocaps: ", 11)) bad |= 8;
    if (icecaps_probe(c, NULL, "{\"input\":{\"nope\":1}}") || strncmp(icecaps_last_error(), "inputcaps: ", 11)) bad |= 16;
    icecaps_snapshot *s = icecaps_probe(c, "{\"display\":false}", NULL);
    if (!s || icecaps_display(s) || !icecaps_audio(s) || icecaps_snapshot_generation(s) != 1) bad |= 32;
    icecaps_snapshot_free(s);
    icecaps_snapshot_free(NULL); icecaps_context_free(NULL); icecaps_string_free(NULL);
    icecaps_context_free(c);
    printf("errors %d\n", bad);
    return bad;
}
C
cc -std=c11 -Wall -Werror -Iinclude "$out/errors.c" -Ltarget/release -licecaps -o "$out/errors"
"$out/errors" "$out/combined/living" > /dev/null && say "errors name the library" ok || bad "errors" "$("$out/errors" "$out/combined/living")"
if command -v valgrind >/dev/null; then
  valgrind -q --error-exitcode=9 --leak-check=full --show-possibly-lost=no --errors-for-leak-kinds=definite \
    "$out/probe-c" "$out/combined/living" > /dev/null && say "C example (valgrind)" ok || bad "C example (valgrind)"
else
  bad "valgrind" "not installed (scripts/provision.sh)"
fi
[ "$fail" = 0 ] && echo "gate-examples: PASS" || echo "gate-examples: FAIL"
exit "$fail"
