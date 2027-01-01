#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# Never merged: the slow-library and constructor tests against the first stand-ins (6a47370e) and preview.15 (1a5c64c).
set -uo pipefail
if [ "${1:-}" != inside ]; then
  T=crates/icecaps-ffi/syslibs/tests; W="$PWD/w"; mkdir -p "$W"
  sudo apt-get update -qq; sudo apt-get install -y -qq --no-install-recommends podman libxcb1 >/dev/null
  for x in preview15:1a5c64c first:6a47370e new:HEAD; do
    v=${x%%:*}; git worktree add -q "wt-$v" "${x#*:}" || exit 1; (cd "wt-$v" && bash scripts/build-portable.sh | tail -1 | cut -c1-60); mkdir "$W/$v"; cp "wt-$v/target/portable/libicecaps.so.1" "$W/$v/" || exit 1
  done
  cc -O1 -Iinclude $T/live.c "$W/new/libicecaps.so.1" -pthread -ldl -o "$W/live"; cc -shared -fPIC $T/slow.c -o "$W/slow.so"
  cc -shared -fPIC -Iinclude $T/early.c "$W/new/libicecaps.so.1" -o "$W/early.so"; cp before.sh "$W/"
  sed 's/{\\"audio\\".*}}"/NULL/; s/"{\\"audio.*}"/NULL/' $T/early.c > "$W/early-default.c"; grep -n icecaps_probe "$W/early-default.c"
  cc -shared -fPIC -Iinclude "$W/early-default.c" "$W/new/libicecaps.so.1" -o "$W/early-default.so"
  exec podman run --rm -v "$W:/w:ro" docker.io/library/ubuntu:24.04 bash /w/before.sh inside
fi
export DEBIAN_FRONTEND=noninteractive XDG_RUNTIME_DIR=/run/u HOME=/root DISPLAY=:7 XDG_SESSION_TYPE=x11; mkdir -p -m 700 /run/u
apt-get update -qq >/dev/null 2>&1
apt-get install -y -qq --no-install-recommends jq libasound2t64 libasound2-data libpipewire-0.3-0t64 libpulse0 libxcb1 pipewire pipewire-bin wireplumber pipewire-pulse pulseaudio-utils xvfb gdb >/dev/null 2>&1
Xvfb :7 >/dev/null 2>&1 & pipewire >/dev/null 2>&1 & sleep 1; wireplumber >/dev/null 2>&1 & pipewire-pulse >/dev/null 2>&1 &
for _ in $(seq 50); do pactl info >/dev/null 2>&1 && break; sleep 0.2; done; pactl load-module module-null-sink sink_name=ice-null >/dev/null; sleep 2
for v in preview15 first new; do
  echo "== $v"; export LD_LIBRARY_PATH=/w/$v
  for s in "" /w/slow.so; do for _ in 1 2 3; do LD_AUDIT=$s timeout 60 /w/live first /tmp/o; echo "  first probe, default limits, ${s:+slow}${s:-normal} libraries: $(jq '[.. | objects | select(.reason? == "timeout")] | length' /tmp/o) timeouts, ice-null $(grep -c ice-null /tmp/o)"; done; done
  for e in early early-default; do
    timeout -s KILL 20 env LD_PRELOAD=/w/$e.so /w/live load > /tmp/e 2>&1; echo "  $e, constructor at the start: $(tr '\n' ' ' < /tmp/e)"
    timeout -s KILL 20 /w/live plugin /w/$e.so > /tmp/e 2>&1; echo "  $e, constructor in a plugin: $(tr '\n' ' ' < /tmp/e)"
  done
  /w/live plugin /w/early.so >/dev/null 2>&1 & p=$!; sleep 8; gdb -batch -p $p -ex 'thread apply all bt 14' 2>/dev/null | grep -E '^(Thread|#)' | cut -c1-150; kill -9 $p
done
echo "== PipeWire, PulseAudio and X stopped"; pkill pipewire; pkill wireplumber; pkill Xvfb; sleep 1
for v in preview15 first new; do LD_LIBRARY_PATH=/w/$v timeout -s KILL 20 /w/live plugin /w/early.so > /tmp/e 2>&1; echo "  $v, constructor in a plugin: $(tr '\n' ' ' < /tmp/e)"; done
