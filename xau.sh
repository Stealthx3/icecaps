#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# Never merged: libXau's buffer with and without a cure, and who dies of SIGPIPE when a server hangs up.
set -uo pipefail; export DEBIAN_FRONTEND=noninteractive DEBUGINFOD_URLS=
apt-get update -qq > /dev/null 2>&1; apt-get install -y -qq --no-install-recommends gcc libc6-dev libxcb1-dev libasound2t64 libpulse0 libpipewire-0.3-0t64 libxcb1 libdbus-1-3 xvfb python3 pipewire pipewire-bin pipewire-pulse pulseaudio-utils gdb libc6-dbg dbus > /tmp/apt 2>&1 || tail -3 /tmp/apt
cd /w; for p in parts own-x; do gcc -O1 -g -Iinclude $p.c lib/normal/libicecaps.so.1 -lxcb -pthread -Wl,--allow-shlib-undefined -o /tmp/$p; done; gcc -shared -fPIC prime.c -ldl -o /tmp/prime.so
mkdir -p -m 700 /tmp/u; mkdir -p /tmp/.X11-unix; chmod 1777 /tmp/.X11-unix; export HOME=/root XDG_RUNTIME_DIR=/tmp/u; unset XAUTHORITY; : > /tmp/empty; ulimit -c 0
T=GLIBC_TUNABLES=glibc.malloc.tcache_count=0
run() { local l="$1" n="$2"; shift 2; : > /tmp/rc; for _ in $(seq "$n"); do timeout 30 env "$@" > /dev/null 2>&1 < /dev/null; echo $? >> /tmp/rc; done 2> /dev/null; echo "COUNT $l: $(sort /tmp/rc | uniq -c | awk '{printf "%s x exit %s; ", $1, $2}')"; }
L=LD_LIBRARY_PATH=/w/lib/normal
Xvfb :7 -noreset > /dev/null 2>&1 & sleep 2; export DISPLAY=:7 XDG_SESSION_TYPE=x11
run "displays, as it is" 1000 $L $T /tmp/parts d
run "displays, buffer filled first" 1000 $L $T LD_PRELOAD=/tmp/prime.so /tmp/parts d
run "app's own connections, no IceCaps call" 1000 $L $T /tmp/own-x 0
run "app's own connections, buffer filled first" 1000 $L $T LD_PRELOAD=/tmp/prime.so /tmp/own-x 0
run "one own connection and one probe" 2000 $L $T /tmp/own-x 1
run "one own connection and one probe, buffer filled first" 2000 $L $T LD_PRELOAD=/tmp/prime.so /tmp/own-x 1
pipewire > /dev/null 2>&1 & sleep 1; pipewire-pulse > /dev/null 2>&1 & sleep 2; pactl info | grep 'Server Name'
run "sound, SSH_CONNECTION set (libpulse asks X11)" 1000 $L $T SSH_CONNECTION=x /tmp/parts a
run "sound, SSH_CONNECTION set, buffer filled first" 1000 $L $T SSH_CONNECTION=x LD_PRELOAD=/tmp/prime.so /tmp/parts a
pkill pipewire; Xvfb :8 > /dev/null 2>&1 & sleep 2; export XAUTHORITY=/tmp/empty
run "SIGPIPE: Xvfb -noreset" 1000 $L /tmp/parts d
run "SIGPIPE: Xvfb that resets after its last client" 1000 $L DISPLAY=:8 /tmp/parts d
unset DISPLAY XDG_SESSION_TYPE; rm -rf /tmp/u/*
hang() { local l="$1" s="$2" w="$3"; shift 3; python3 /w/hangup.py "$s" & local p=$!; sleep 1; run "SIGPIPE: $l hangs up, part $w" 200 $L "$@" /tmp/parts "$w"
  env $L "$@" gdb -batch -ex run -ex bt --args /tmp/parts "$w" 2>&1 < /dev/null | grep -A14 SIGPIPE | cut -c1-150; kill $p; rm -rf "$s"; }
hang X11 /tmp/.X11-unix/X9 d DISPLAY=:9 XDG_SESSION_TYPE=x11
hang Wayland /tmp/u/wayland-9 d WAYLAND_DISPLAY=wayland-9 XDG_SESSION_TYPE=wayland
hang PipeWire /tmp/u/pipewire-0 a X=1
hang PulseAudio /tmp/u/pulse/native a X=1
for p in a d i; do hang "D-Bus session" /tmp/u/bus $p DBUS_SESSION_BUS_ADDRESS=unix:path=/tmp/u/bus; hang "D-Bus system" /tmp/u/sys $p DBUS_SYSTEM_BUS_ADDRESS=unix:path=/tmp/u/sys; done
echo end
