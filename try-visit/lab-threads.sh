#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# Snap guest, after live-sound.sh snap: the X11 checks of check-syslibs.sh on a whole Ubuntu system instead of in a container.
# First probes from eight threads at once (XAUTHORITY unset, glibc's per-thread cache off), in an ordinary session and over
# SSH, and an X server that hangs up, with the programs check-syslibs.sh built on the main guest (~/syslibs).
# lab-threads.sh [RUNS]   Packages that weren't there before go again.
set -uo pipefail
n="${1:-300}"; S="$HOME/syslibs"; W="$HOME/threads"; rm -rf "$W"; mkdir -p "$W"; export DEBIAN_FRONTEND=noninteractive
unset XAUTHORITY SSH_CONNECTION SSH_CLIENT SSH_TTY WAYLAND_DISPLAY
export XDG_RUNTIME_DIR="/run/user/$(id -u)" DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$(id -u)/bus" DISPLAY=:7 XDG_SESSION_TYPE=x11
fail=0; bad() { echo "  FAIL: $*"; fail=1; }
installed() { dpkg-query -W -f='${Package} ${db:Status-Abbrev}\n' | awk '$2 == "ii" {print $1}' | sort; }
installed > "$W/before"
sudo apt-get update -qq > /dev/null 2>&1
sudo apt-get install -y -qq --no-install-recommends xvfb pipewire pipewire-pulse wireplumber pulseaudio-utils libasound2t64 libxcb1 > "$W/apt.log" 2>&1 || { tail -3 "$W/apt.log"; echo "threads: FAIL (packages)"; exit 1; }
systemctl --user daemon-reload
systemctl --user start pipewire.socket pipewire-pulse.socket pipewire.service wireplumber.service pipewire-pulse.service
for _ in $(seq 50); do pactl info > /dev/null 2>&1 && break; sleep 0.2; done
m="$(pactl load-module module-null-sink sink_name=ice-null)" || bad "no test sink"
[ -d /tmp/.X11-unix ] || sudo mkdir -m 1777 /tmp/.X11-unix # only root's X server makes it
Xvfb :7 -screen 0 1280x720x24 -noreset > /dev/null 2>&1 & xv=$!; sleep 2
live() { LD_LIBRARY_PATH="$S/normal" timeout 120 "$S/live" "$@"; }
live probe "$W/all" && grep -q ice-null "$W/all" && grep -q 'RANDR 1\.' "$W/all" || bad "a plain probe doesn't reach PipeWire and the X server"
at_once() { # label
  local b=0; : > "$W/why"
  for _ in $(seq "$n"); do GLIBC_TUNABLES=glibc.malloc.tcache_count=0 live threads ice-null 'RANDR 1.' > "$W/o" 2>&1 || { echo "exit $?: $(grep -v '^ALSA lib' "$W/o" | head -1)" >> "$W/why"; b=$((b + 1)); }; done
  echo "  first probes from eight threads, $1: $b of $n processes failed"; sort "$W/why" | uniq -c; [ $b = 0 ]; }
at_once "an ordinary session" || bad "eight threads"
SSH_CONNECTION=x at_once "over SSH" || bad "eight threads over SSH"
slow_x() { local what="$1"; shift; LD_LIBRARY_PATH="$S/normal" timeout 120 env --default-signal=PIPE SLOW="$what" LD_PRELOAD="$S/x11.so" "$@" > "$W/o" 2>&1; }
slow_x auth "$S/x11" own 4; [ $? = 66 ] || bad "libXau: two connections at once weren't noticed, so this shows nothing"
slow_x auth "$S/live" threads 'RANDR 1.'; rc=$?
[ $rc = 0 ] && ! grep -q 'libXau was asked' "$W/o" && echo "  libXau: not asked" || bad "libXau: $(grep Xau "$W/o" | tail -1) (exit $rc)"
SSH_CONNECTION=x slow_x auth "$S/live" threads 'RANDR 1.'; rc=$?
grep -q 'libXau was asked' "$W/o" || bad "libXau over SSH: not asked, so this shows nothing"
[ $rc = 0 ] && echo "  libXau over SSH: asked $(grep -c 'was asked' "$W/o") times, never by two threads at once" || bad "libXau over SSH (exit $rc)"
"$S/x11" hang-up /tmp/.X11-unix/X9 & h=$!; sleep 1; kill -0 $h || bad "the X server that hangs up doesn't run"
DISPLAY=:9 slow_x write "$S/x11" own 1; [ $? = 141 ] || bad "SIGPIPE: the X server's hanging up had no effect, so this shows nothing"
delayed() { grep -c 'write to the X server was delayed' "$W/o"; }
DISPLAY=:9 slow_x write "$S/live" probe "$W/hung"; rc=$?; k=$(delayed); [ "$k" -gt 0 ] || bad "nothing written to the X server that hangs up, so this shows nothing"
[ $rc = 0 ] && echo "  an X server that hangs up doesn't end the app ($k late writes)" || bad "an X server that hangs up ends the app (exit $rc)"
SSH_CONNECTION=x DISPLAY=:9 slow_x write "$S/live" probe "$W/hung"; rc=$?; [ "$(delayed)" -gt "$k" ] || bad "over SSH libpulse wrote nothing to the X server that hangs up, so this shows nothing"
[ $rc = 0 ] && echo "  nor over SSH ($(delayed) late writes)" || bad "the same over SSH (exit $rc)"
kill $h $xv 2>/dev/null; pactl unload-module "$m"
systemctl --user stop pipewire.socket pipewire-pulse.socket pipewire-pulse wireplumber pipewire 2>/dev/null
installed | comm -13 "$W/before" - > "$W/added"; [ ! -s "$W/added" ] || sudo apt-get purge -y -qq $(cat "$W/added") > /dev/null 2>&1
echo "  core files: $(ls /var/tmp/cores 2>/dev/null | wc -l)"
[ $fail = 0 ] && echo "threads: PASS" || echo "threads: FAIL"; exit $fail
