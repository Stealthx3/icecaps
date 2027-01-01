#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# Never merged: how often eight first probes at once crash with a sound card, linked and with the stand-ins.
set -uo pipefail
if [ "${1:-}" != inside ]; then
  sudo apt-get update -qq; sudo apt-get install -y -qq "linux-modules-extra-$(uname -r)" 2>&1 | tail -1; uname -r
  sudo modprobe snd-dummy; sudo modprobe snd-aloop; cat /proc/asound/cards || { echo "NO SOUND CARD HERE"; exit 1; }
  sudo chmod -R a+rwX /dev/snd; sudo apt-get install -y -qq --no-install-recommends podman libasound2-dev > /dev/null
  W="$PWD/w"; mkdir -p "$W"; T=crates/icecaps-ffi/syslibs/tests
  for v in linked normal; do [ $v = linked ] && export ICECAPS_SYSLIBS=linked || unset ICECAPS_SYSLIBS; bash scripts/build-portable.sh | tail -1 | cut -c1-40; mkdir "$W/$v"; cp target/portable/libicecaps.so.1 "$W/$v/"; done
  cc -O1 -g -Iinclude $T/live.c "$W/normal/libicecaps.so.1" -pthread -ldl -o "$W/live"; cc -O1 -g race.c -lasound -pthread -o "$W/race"; cp race.sh "$W/"
  exec podman run --rm --device /dev/snd --security-opt unmask=/proc/asound --cap-add SYS_PTRACE --security-opt seccomp=unconfined -v "$W:/w:ro" docker.io/library/ubuntu:24.04 bash /w/race.sh inside
fi
export DEBIAN_FRONTEND=noninteractive DEBUGINFOD_URLS=
apt-get update -qq >/dev/null 2>&1; apt-get install -y -qq --no-install-recommends libasound2t64 libasound2-data libpipewire-0.3-0t64 libpulse0 libxcb1 gdb valgrind libc6-dbg >/dev/null 2>&1
grep '\]:' /proc/asound/cards
many() { local l="$1" n="$2" bad=0; shift 2; for _ in $(seq "$n"); do timeout 60 "$@" > /tmp/o 2>&1; r=$?; [ $r -lt 124 ] || { bad=$((bad + 1)); echo "$r $(grep -v '^ALSA lib' /tmp/o | head -1)" >> "/tmp/$l"; }; done; echo "$l: $bad of $n crashed"; sort "/tmp/$l" 2>/dev/null | uniq -c; }
for v in linked normal linked normal; do LD_LIBRARY_PATH=/w/$v many "$v" 400 /w/live threads ''; done
many alsa-alone 400 /w/race
for v in linked normal; do for _ in $(seq 150); do LD_LIBRARY_PATH=/w/$v gdb -batch -ex run -ex 'bt 16' --args /w/live threads '' > /tmp/g 2>&1; grep -qE 'SIGABRT|SIGSEGV' /tmp/g && { echo "== $v"; grep -E '^#|SIG' /tmp/g | cut -c1-170; break; }; done; done
for _ in $(seq 150); do gdb -batch -ex run -ex 'bt 16' /w/race > /tmp/g 2>&1; grep -qE 'SIGABRT|SIGSEGV' /tmp/g && { echo "== alsa alone"; grep -E '^#|SIG' /tmp/g | cut -c1-170; break; }; done
echo "== valgrind, alsa alone"; valgrind --num-callers=14 /w/race 2>&1 | grep -A26 -m1 Invalid | cut -c1-140; true
