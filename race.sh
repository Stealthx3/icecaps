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
for v in $BUILDS; do unset ICECAPS_SYSLIBS; b=build-symbols.sh; [ $v != linked ] || export ICECAPS_SYSLIBS=linked; [ $v != asan ] || b=build-asan.sh
    bash $b > build.log 2>&1 || { tail -30 build.log; exit 1; }; mkdir "$W/$v"; cp target/portable/libicecaps.so.1 "$W/$v/"; done
  cc -O1 -g -Iinclude parts.c "$W/${BUILDS%% *}/libicecaps.so.1" -pthread -Wl,--allow-shlib-undefined -o "$W/parts"; echo "$CASES" > "$W/cases"
  cc -O1 -g -Iinclude $T/live.c "$W/${BUILDS%% *}/libicecaps.so.1" -pthread -ldl -Wl,--allow-shlib-undefined -o "$W/live"; cc -O1 -g race.c -lasound -pthread -o "$W/race"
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
# BUILD WHAT HOW N: what is the program's letters or "all" (icecaps_probe); at most 420 seconds each, the count is what ran.
while read -r v what how n <&3; do
  [ -n "$v" ] || continue
  cmd=("$W/parts" "$what"); [ "$what" != all ] || cmd=("$W/live" threads '')
  e=(LD_LIBRARY_PATH="$W/$v"); pre=()
  case "$how" in
    plain) ;;
    no-pipewire) e+=(PIPEWIRE_REMOTE=/nonexistent/none) ;;
    no-pulse) e+=(PULSE_SERVER=unix:/nonexistent/none) ;;
    no-cards) pre=(unshare -m bash -c 'mount -t tmpfs none /dev/snd; mount -t tmpfs none /proc/asound; exec "$@"' x) ;;
    check) e+=(LD_PRELOAD=libc_malloc_debug.so.0 MALLOC_CHECK_=3 MALLOC_PERTURB_=165) ;;
    perturb) e+=(MALLOC_PERTURB_=165) ;;
    asan) e+=(LD_PRELOAD=libasan.so.8 ASAN_OPTIONS=detect_leaks=0:abort_on_error=1:disable_coredump=0) ;;
  esac
  bad=0; ran=0; s=$SECONDS; : > /tmp/why; : > /tmp/first
  while [ $ran -lt "$n" ] && [ $((SECONDS - s)) -lt 420 ]; do
    ran=$((ran + 1)); "${pre[@]}" timeout 60 env "${e[@]}" "${cmd[@]}" < /dev/null > /tmp/o 2>&1; r=$?
    [ $r = 0 ] || { bad=$((bad + 1)); echo "exit $r $(grep -v '^ALSA lib' /tmp/o | grep -m1 . | cut -c1-120)" >> /tmp/why; [ -s /tmp/first ] || cp /tmp/o /tmp/first; }
  done
  echo "COUNT $v $what $how: $bad of $ran failed in $((SECONDS - s)) s"; sort /tmp/why | uniq -c | sort -rn | head -6
  grep -A70 -m1 'ERROR: AddressSanitizer' /tmp/first | cut -c1-180
  for c in $(ls /tmp/cores/core.* 2>/dev/null | head -2); do echo "--- core"; LD_LIBRARY_PATH="$W/$v" gdb -batch -ex bt -ex 'thread apply all bt 12' "${cmd[0]}" "$c" 2>/dev/null | grep -E '^#|^Thread' | cut -c1-190 | head -110; done; rm -f /tmp/cores/core.*
done 3< "$W/cases"
echo end
