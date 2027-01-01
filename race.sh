#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# Never merged: how often eight first probes at once crash with a sound card, linked and with the stand-ins. The runner's
# kernel has no sound modules, so a small virtual machine on the runner runs Ubuntu's normal kernel with the same files.
set -uo pipefail
W="$(cd "$(dirname "$0")" && pwd)/w"
if [ "${1:-}" != inside ]; then
  export DEBIAN_FRONTEND=noninteractive
  sudo apt-get update -qq
  sudo apt-get install -y -qq --no-install-recommends podman libasound2-dev libasound2-data libpipewire-0.3-0t64 libpulse0 libxcb1 gdb valgrind \
    virtme-ng qemu-system-x86 busybox-static udev kmod linux-image-generic > apt.log 2>&1 || tail -5 apt.log
  K="$(find /lib/modules -name 'snd-dummy.ko*' | sort -V | tail -1 | cut -d/ -f4)"; echo "kernel: $K"; ls -la /dev/kvm /boot/vmlinuz-"$K"
  [ -n "$K" ] || exit 1
  sudo chmod a+rw /dev/kvm; sudo chmod a+r /boot/vmlinuz-"$K"
  mkdir -p "$W"; T=crates/icecaps-ffi/syslibs/tests
  for v in linked normal; do [ $v = linked ] && export ICECAPS_SYSLIBS=linked || unset ICECAPS_SYSLIBS; bash scripts/build-portable.sh | tail -1 | cut -c1-40; mkdir "$W/$v"; cp target/portable/libicecaps.so.1 "$W/$v/"; done
  cc -O1 -g -Iinclude $T/live.c "$W/normal/libicecaps.so.1" -pthread -ldl -o "$W/live"; cc -O1 -g race.c -lasound -pthread -o "$W/race"
  timeout 1500 script -qec "vng -v -r /boot/vmlinuz-$K --cpus 4 --memory 4G --user root --rwdir $W -- bash $PWD/race.sh inside" /dev/null > vm.log 2>&1; echo "vm: $?"
  grep -q '^results' "$W/out" 2>/dev/null || tail -40 vm.log; cat "$W/out"; exit
fi
exec > "$W/out" 2>&1; echo results; uname -r; export DEBUGINFOD_URLS= HOME=/tmp
modprobe snd-dummy; modprobe snd-aloop; udevadm settle 2>/dev/null; ls /dev/snd; grep '\]:' /proc/asound/cards
many() { local l="$1" n="$2" bad=0; shift 2; for _ in $(seq "$n"); do timeout 60 "$@" > /tmp/o 2>&1; r=$?; [ $r -lt 124 ] || { bad=$((bad + 1)); echo "$r $(grep -v '^ALSA lib' /tmp/o | head -1)" >> "/tmp/$l"; }; done; echo "$l: $bad of $n crashed"; sort "/tmp/$l" 2>/dev/null | uniq -c; }
for v in linked normal linked normal; do LD_LIBRARY_PATH=$W/$v many "$v" 300 "$W/live" threads ''; done
LD_LIBRARY_PATH=$W/normal many one-context 200 "$W/live" probe /tmp/p 2
many alsa-alone 300 "$W/race"
for v in linked normal; do for _ in $(seq 100); do LD_LIBRARY_PATH=$W/$v gdb -batch -ex run -ex 'bt 16' --args "$W/live" threads '' > /tmp/g 2>&1; grep -qE 'SIGABRT|SIGSEGV' /tmp/g && { echo "== $v"; grep -E '^#|SIG' /tmp/g | cut -c1-170; break; }; done; done
for _ in $(seq 100); do gdb -batch -ex run -ex 'bt 16' "$W/race" > /tmp/g 2>&1; grep -qE 'SIGABRT|SIGSEGV' /tmp/g && { echo "== alsa alone"; grep -E '^#|SIG' /tmp/g | cut -c1-170; break; }; done
echo "== valgrind, alsa alone"; for _ in 1 2 3 4 5; do valgrind --fair-sched=yes --num-callers=14 "$W/race" > /tmp/v 2>&1; grep -q Invalid /tmp/v && break; done; grep -A30 -m1 Invalid /tmp/v | cut -c1-140; echo end
