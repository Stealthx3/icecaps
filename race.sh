#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# Never merged: how often eight first probes at once crash with a sound card, linked and with the stand-ins. The runner's
# kernel has no sound modules, so a small virtual machine on the runner runs Ubuntu's normal kernel with the same files.
set -uo pipefail
W="$(cd "$(dirname "$0")" && pwd)/w"
if [ "${1:-}" != inside ]; then
  export DEBIAN_FRONTEND=noninteractive
  sudo apt-get update -qq
  sudo apt-get install -y -qq --no-install-recommends podman libasound2-dev libasound2-data libpipewire-0.3-0t64 libpulse0 libxcb1 gdb valgrind libc6-dbg jq pipewire pipewire-bin wireplumber pipewire-pulse pulseaudio-utils xvfb \
    virtme-ng qemu-system-x86 busybox-static udev kmod linux-image-generic > apt.log 2>&1 || tail -5 apt.log
  K="$(find /lib/modules -name 'snd-dummy.ko*' | sort -V | tail -1 | cut -d/ -f4)"; echo "kernel: $K"; ls -la /dev/kvm /boot/vmlinuz-"$K"
  [ -n "$K" ] || exit 1
  sudo chmod a+rw /dev/kvm; sudo chmod a+r /boot/vmlinuz-"$K"
  mkdir -p "$W"; T=crates/icecaps-ffi/syslibs/tests
  for v in linked normal; do [ $v = linked ] && export ICECAPS_SYSLIBS=linked || unset ICECAPS_SYSLIBS; bash scripts/build-portable.sh | tail -1 | cut -c1-40; mkdir "$W/$v"; cp target/portable/libicecaps.so.1 "$W/$v/"; done
  cc -O1 -g -Iinclude $T/live.c "$W/normal/libicecaps.so.1" -pthread -ldl -o "$W/live"; cc -O1 -g race.c -lasound -pthread -o "$W/race"
  timeout 2400 script -qec "vng -v -r /boot/vmlinuz-$K --cpus 4 --memory 6G --user root --rwdir $W --qemu-opts='-device intel-hda -device hda-duplex' -- bash $PWD/race.sh inside" /dev/null > vm.log 2>&1; echo "vm: $?"
  grep -q '^results' "$W/out" 2>/dev/null || tail -40 vm.log; cat "$W/out"; exit
fi
exec > "$W/out" 2>&1; echo results; uname -r; export DEBUGINFOD_URLS= HOME=/tmp
modprobe snd-dummy; modprobe snd-hda-intel; udevadm settle 2>/dev/null; sleep 2; grep '\]:' /proc/asound/cards
L=/usr/lib/x86_64-linux-gnu; export XDG_RUNTIME_DIR=/tmp/u DISPLAY=:7 XDG_SESSION_TYPE=x11; mkdir -p -m 700 /tmp/u /tmp/cores; mkdir -p /tmp/.X11-unix; chmod 1777 /tmp/.X11-unix
Xvfb :7 > /dev/null 2>&1 & pipewire > /tmp/pw.log 2>&1 & sleep 1; wireplumber > /dev/null 2>&1 & pipewire-pulse > /dev/null 2>&1 &
for _ in $(seq 50); do pactl info > /dev/null 2>&1 && break; sleep 0.2; done; pactl load-module module-null-sink sink_name=ice-null; sleep 2; pactl info | grep 'Server Name'
ulimit -c unlimited; echo '/tmp/cores/core.%p' > /proc/sys/kernel/core_pattern
S0=$SECONDS
many() { local l="$1" n="$2" bad=0 r; shift 2; : > /tmp/why; for _ in $(seq "$n"); do timeout 60 "$@" > /tmp/o 2>&1; r=$?; [ $r = 0 ] || { bad=$((bad + 1)); echo "$r $(grep -v '^ALSA lib' /tmp/o | head -1)" >> /tmp/why; }; done; echo "$l: $bad of $n failed ($((SECONDS - S0)) s)"; sort /tmp/why | uniq -c; }
cores() { local c; c=$(ls /tmp/cores/core.* 2>/dev/null | head -2); for c in $c; do echo "--- $1, $c"; gdb -batch -ex bt -ex 'thread apply all bt 14' "$2" "$c" 2>/dev/null | grep -E '^#|^Thread' | cut -c1-190 | head -90; done; rm -f /tmp/cores/core.*; }
for k in 1 2; do for v in linked normal; do LD_LIBRARY_PATH=$W/$v many "$v" 400 "$W/live" threads ice-null; LD_LIBRARY_PATH=$W/$v cores "$v" "$W/live"; done; done
for v in linked normal; do export LD_LIBRARY_PATH=$W/$v; for k in 1 2 3; do timeout 400 valgrind --fair-sched=yes --undef-value-errors=no --num-callers=24 --log-file=/tmp/v "$W/live" threads '' > /dev/null 2>&1; echo "valgrind, $v, run $k: $(grep 'ERROR SUMMARY' /tmp/v) ($((SECONDS - S0)) s)"; grep -A60 -m1 'Invalid\|Mismatched' /tmp/v | cut -c1-170 > /tmp/v1; [ -s /tmp/v1 ] && { cat /tmp/v1; break; }; done; done; unset LD_LIBRARY_PATH
echo end
