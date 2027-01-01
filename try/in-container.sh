#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# Runs in a throwaway ubuntu:24.04 container. /t holds the files under test.
set -uo pipefail
L=/usr/lib/x86_64-linux-gnu
declare -A lib=([icecaps-now]=/t/now/lib/libicecaps.so.1 [icecaps-lazy]=/t/lazy/libicecaps.so.1
  [audiocaps]=/t/ac/lib/libaudiocaps.so.1 [displaycaps]=/t/dc/lib/libdisplaycaps.so.1 [inputcaps]=/t/inc/lib/libinputcaps.so.1)
order=(icecaps-now icecaps-lazy audiocaps displaycaps inputcaps)
loads() { for n in "${order[@]}"; do printf '  %-13s %s\n' "$n" "$(/t/load "${lib[$n]}" | sed 's/cannot open shared object file: No such file or directory/missing/')"; done; }
echo "== a system with none of the four libraries"; loads
/t/lazy/icecaps probe > /tmp/none.json; echo "  icecaps-lazy probe exit $?"
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq; apt-get install -y -qq --no-install-recommends libasound2t64 libasound2-data libpipewire-0.3-0t64 libpulse0 \
  libxcb1 pipewire pipewire-bin wireplumber pipewire-pulse pulseaudio-utils xvfb dbus dbus-user-session jq >/dev/null 2>&1 || echo "apt failed"
export XDG_RUNTIME_DIR=/run/u HOME=/root; mkdir -p -m700 /run/u
eval "$(dbus-launch --sh-syntax)"
Xvfb :7 -screen 0 1280x720x24 >/dev/null 2>&1 & export DISPLAY=:7 XDG_SESSION_TYPE=x11
pipewire >/dev/null 2>&1 & sleep 1; wireplumber >/dev/null 2>&1 & pipewire-pulse >/dev/null 2>&1 & sleep 3
pactl load-module module-null-sink sink_name=ice-null; sleep 2; pactl info | grep 'Server Name'
norm='del(.. | .probed_at?, .captured_at?, .generation?, .timestamp?, .duration_ms?, .elapsed_ms?, .monotonic_ns?, .read_at_ms?, .taken_at_ms?)'
paths='[paths(scalars) as $p | {k: ($p|map(tostring)|join(".")), v: getpath($p)}] | .[] | "\(.k) = \(.v)"'
run() { timeout 60 /t/load "$1" "$2" >/dev/null; local rc=$?; [ $rc = 0 ] && jq -S "$norm" "$2" | jq -r "$paths" > "$2.txt"; return $rc; }
apt-get install -y -qq --no-install-recommends gdb >/dev/null 2>&1
gdb -batch -ex run -ex bt -ex 'info registers' -ex 'x/6i $pc' --args /t/lazy/icecaps probe 2>&1 | grep -v '^\[New\|^\[Thread\|^{' | cut -c1-220 | head -60
echo "== all four present, PipeWire, its PulseAudio side and an X server running"; loads
run "${lib[icecaps-now]}" /tmp/now1; run "${lib[icecaps-now]}" /tmp/now2; run "${lib[icecaps-lazy]}" /tmp/all; echo "  lazy exit $?"
echo "  $(wc -l < /tmp/all.txt) values; ice-null in now: $(grep -c ice-null /tmp/now1.txt), lazy: $(grep -c ice-null /tmp/all.txt)"
echo "  differences between two probes of today's library (this is noise):"; diff /tmp/now1.txt /tmp/now2.txt | head -12
echo "  differences between today's library and the lazy one:"; diff /tmp/now1.txt /tmp/all.txt | head -20
[ -s /tmp/all.txt ] || exit 1
for m in libpipewire-0.3.so.0 libpulse.so.0 libasound.so.2 libxcb.so.1 "libpipewire-0.3.so.0 libpulse.so.0 libasound.so.2 libxcb.so.1"; do
  echo "== without $m"
  mkdir -p /gone; for f in $m; do mv "$L/$f"* /gone/; done
  loads
  run "${lib[icecaps-lazy]}" /tmp/miss; echo "  icecaps-lazy probe exit $?"
  /t/lazy/icecaps probe > /dev/null; echo "  icecaps-lazy command exit $?"
  diff /tmp/all.txt /tmp/miss.txt | grep '^>' | grep -E 'layers|servers|reason|detail' | grep -v provenance | cut -c1-230 | head -16
  for p in audio display input; do echo "  $p values: $(grep -c "^$p\." /tmp/all.txt) -> $(grep -c "^$p\." /tmp/miss.txt)"; done
  mv /gone/* "$L/"
done
exit 0
