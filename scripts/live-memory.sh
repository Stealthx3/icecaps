#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# live-memory.sh OLD_ARCHIVE NEW_ARCHIVE — lab main guest: live probes through libicecaps.so.1 under valgrind
# with a real PipeWire running; every other gate replays captures or has no sound server. Takes two release or
# preview archives. The old one must hold a known fault (AudioCaps before 1.1.6), or a pass proves nothing;
# the new one must show no invalid access and no loss that grows with the number of probes.
#   icesuite lab put <each archive> /home/lab/archives/
#   icesuite lab exec 'bash scripts/live-memory.sh ~/archives/<old> ~/archives/<new>'
# PipeWire runs in a private runtime folder. Packages this script added go again afterwards, so the other
# gates' guest stays as it was.
set -uo pipefail
old="$(realpath "$1")"; new="$(realpath "$2")"
W="$(mktemp -d "$HOME/live-memory.XXXXXX")"; fail=0; bad() { echo "memory: $*"; fail=1; }
export DEBIAN_FRONTEND=noninteractive
installed() { dpkg-query -W -f='${Package} ${db:Status-Abbrev}\n' | awk '$2 == "ii" {print $1}' | sort; }
installed > "$W/before"
sudo apt-get update -qq >/dev/null 2>&1
sudo apt-get install -y -qq --no-install-recommends pipewire pipewire-bin wireplumber dbus valgrind binutils > "$W/apt.log" 2>&1 || { tail -3 "$W/apt.log"; bad "packages missing"; }
for v in old new; do mkdir "$W/$v"; tar -C "$W/$v" --strip-components=1 -xzf "${!v}" || bad "can't unpack $v"; done
cat > "$W/probe.c" <<'C'
#include <stdio.h>
#include <stdlib.h>
#include "icecaps.h"
int main(int argc, char **argv) { /* probes, options or "-"; the last snapshot on stdout */
    int n = argc > 1 ? atoi(argv[1]) : 1;
    const char *options = argc > 2 && argv[2][0] != '-' ? argv[2] : NULL;
    icecaps_context *ctx = icecaps_context_new();
    if (!ctx) { fprintf(stderr, "context: %s\n", icecaps_last_error()); return 2; }
    for (int i = 0; i < n; i++) {
        icecaps_snapshot *s = icecaps_probe(ctx, NULL, options);
        if (!s) { fprintf(stderr, "probe: %s\n", icecaps_last_error()); return 3; }
        if (i == n - 1) { char *j = icecaps_snapshot_json(s); puts(j ? j : "null"); icecaps_string_free(j); }
        icecaps_snapshot_free(s);
    }
    icecaps_context_free(ctx);
    return 0;
}
C
for v in old new; do cc -std=c11 -g -I"$W/$v/include" "$W/probe.c" -L"$W/$v/lib" -licecaps -o "$W/$v/probe" || bad "can't build the probe ($v)"; done
mkdir -p "$W/config/pipewire/pipewire.conf.d"; mkdir -m 700 "$W/run"
cat > "$W/config/pipewire/pipewire.conf.d/sink.conf" <<'P'
context.objects = [ { factory = adapter args = { factory.name = support.null-audio-sink node.name = "ice-null" node.description = "Ice null sink" media.class = Audio/Sink audio.position = [ FL FR ] object.linger = true } } ]
P
cat > "$W/session.sh" <<'S'
set -u; W="$1"
export XDG_RUNTIME_DIR="$W/run" XDG_CONFIG_HOME="$W/config" XDG_STATE_HOME="$W/state"
pipewire > "$W/pipewire.log" 2>&1 & pw=$!
for _ in $(seq 50); do [ -S "$W/run/pipewire-0" ] && break; sleep 0.2; done
wireplumber > "$W/wireplumber.log" 2>&1 & wp=$!
sleep 4
echo "null sink nodes: $(pw-cli ls Node 2>/dev/null | grep -c ice-null)"
ALL='{"audio":{"deadline_ms":0},"display":{"deadline_ms":0},"input":{"deadline_ms":0}}'
run() { # label library probes options
  LD_LIBRARY_PATH="$W/$2/lib" timeout 600 valgrind --error-exitcode=9 --undef-value-errors=no --leak-check=full \
    --errors-for-leak-kinds=none --num-callers=20 --log-file="$W/$1.vg" "$W/$2/probe" "$3" "$4" > "$W/$1.json" 2> "$W/$1.err"
  echo $? > "$W/$1.rc"; kill -0 $pw 2>/dev/null || echo "PIPEWIRE DIED during $1"
}
run old-2 old 2 "$ALL"; run new-2 new 2 "$ALL"; run new-12 new 12 "$ALL"; run new-default new 3 -
kill $wp $pw
S
dbus-run-session -- bash "$W/session.sh" "$W"
inv() { awk '/Invalid (read|write|free)/ {n++} END {print n + 0}' "$W/$1.vg"; }
lost() { awk '/definitely lost:|indirectly lost:/ {gsub(",", "", $4); n += $4} END {print n + 0}' "$W/$1.vg"; }
sink() { awk '/ice-null/ {n++} END {print n + 0}' "$W/$1.json"; }
for r in old-2 new-2 new-12 new-default; do
  ver="$(python3 -c 'import json,sys; print(json.dumps(json.load(open(sys.argv[1]))["libraries"]))' "$W/$r.json" 2>/dev/null)"
  echo "$r: exit $(cat "$W/$r.rc" 2>/dev/null), $(inv $r) places with invalid accesses, $(lost $r) bytes lost, sink read: $(sink $r), ${ver:-no versions}"
  [ "$(sink $r)" -ge 1 ] && continue
  # The default deadlines can be too short for valgrind; that run only looks for invalid accesses.
  [ $r = new-default ] && echo "  (the sink wasn't read within the default deadlines)" || { bad "$r didn't read PipeWire's sink"; head -3 "$W/$r.err"; }
done
[ "$(inv old-2)" -gt 0 ] || bad "the old library shows no fault, so this check can't tell"
for r in new-2 new-12 new-default; do
  [ "$(cat "$W/$r.rc" 2>/dev/null)" = 0 ] && [ "$(inv $r)" = 0 ] && grep -q 'ERROR SUMMARY' "$W/$r.vg" || { bad "$r"; grep -hA14 'Invalid' "$W/$r.vg" | head -50; }
done
grow=$(( $(lost new-12) - $(lost new-2) )); echo "growth over 10 more probes: $grow bytes"; [ "$grow" -le 1024 ] || bad "loss grows with the number of probes"
echo "the old library's first fault:"; grep -hA10 -m1 'Invalid' "$W/old-2.vg" | cut -c1-140
installed | comm -13 "$W/before" - > "$W/added"
if [ -s "$W/added" ]; then
  xargs -a "$W/added" sudo apt-get purge -y -qq > "$W/purge.log" 2>&1 && echo "removed $(wc -l < "$W/added") added packages" || bad "packages left: see purge.log"
fi
[ $fail = 0 ] && echo "memory: PASS" || echo "memory: FAIL (logs in $W)"
exit $fail
