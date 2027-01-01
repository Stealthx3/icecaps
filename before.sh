#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# Never merged: the slow-library and constructor tests against the first stand-ins (6a47370e) and preview.15 (1a5c64c).
set -uo pipefail
if [ "${1:-}" != inside ]; then
  T=crates/icecaps-ffi/syslibs/tests; W="$PWD/w"; mkdir -p "$W"
  sudo apt-get update -qq; sudo apt-get install -y -qq --no-install-recommends podman libxcb1 >/dev/null
  for x in preview15:1a5c64c new:HEAD; do
    v=${x%%:*}; git worktree add -q "wt-$v" "${x#*:}" || exit 1; (cd "wt-$v" && bash scripts/build-portable.sh | tail -1 | cut -c1-60); mkdir "$W/$v"; cp "wt-$v/target/portable/libicecaps.so.1" "$W/$v/" || exit 1
  done
  cc -O1 -Iinclude $T/live.c "$W/new/libicecaps.so.1" -pthread -ldl -o "$W/live"; cc -shared -fPIC $T/slow.c -o "$W/slow.so"
  cc -shared -fPIC -Iinclude $T/early.c "$W/new/libicecaps.so.1" -o "$W/early.so"; cp before.sh "$W/"
  n=0; for o in '{"audio":{"deadline_ms":0}}' '{"display":{"deadline_ms":0}}' '{"input":{"deadline_ms":0}}' '{}'; do n=$((n+1))
    python3 - "$o" $T/early.c > "$W/e$n.c" <<'P'
import sys,re,json
s=open(sys.argv[2]).read(); i=s.index('icecaps_probe(ctx, NULL, ')+len('icecaps_probe(ctx, NULL, '); j=s.index(');\n',i)
print(s[:i]+json.dumps(sys.argv[1])+s[j:])
P
    cc -shared -fPIC -Iinclude "$W/e$n.c" "$W/new/libicecaps.so.1" -o "$W/e$n.so" || exit 1; echo "e$n: $o"; done
  exec podman run --rm --cap-add SYS_PTRACE --security-opt seccomp=unconfined -v "$W:/w:ro" docker.io/library/ubuntu:24.04 bash /w/before.sh inside
fi
export DEBIAN_FRONTEND=noninteractive XDG_RUNTIME_DIR=/run/u HOME=/root DISPLAY=:7 XDG_SESSION_TYPE=x11; mkdir -p -m 700 /run/u
apt-get update -qq >/dev/null 2>&1
apt-get install -y -qq --no-install-recommends jq libasound2t64 libasound2-data libpipewire-0.3-0t64 libpulse0 libxcb1 pipewire pipewire-bin wireplumber pipewire-pulse pulseaudio-utils xvfb gdb >/dev/null 2>&1
Xvfb :7 >/dev/null 2>&1 & pipewire >/dev/null 2>&1 & sleep 1; wireplumber >/dev/null 2>&1 & pipewire-pulse >/dev/null 2>&1 &
for _ in $(seq 50); do pactl info >/dev/null 2>&1 && break; sleep 0.2; done; pactl load-module module-null-sink sink_name=ice-null >/dev/null; sleep 2
for v in preview15 new; do
  echo "== $v"; export LD_LIBRARY_PATH=/w/$v
  for e in e1 e2 e3 e4; do s=$(date +%s%N); timeout -s KILL 15 /w/live plugin /w/$e.so > /tmp/e 2>&1; echo "  $e, in a plugin: $(tr '\n' ' ' < /tmp/e) $((($(date +%s%N) - s) / 1000000)) ms"; done
  for e in e1 e2 e3; do /w/live plugin /w/$e.so >/dev/null 2>&1 & p=$!; sleep 4; kill -0 $p 2>/dev/null && { echo "-- $e"; gdb -batch -p $p -ex 'thread apply all bt 16' 2>&1 | grep -E '^(Thread|#)' | cut -c1-150; kill -9 $p; }; done
done
