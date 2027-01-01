#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# alsa-race.sh — runs alsa-race.c in throwaway containers (CI). Ubuntu 24.04 (alsa-lib 1.2.11) and Debian 13 (1.2.14): each
# case 100 times, then under valgrind; on Ubuntu also with alsa-lib itself built with the address and the thread checker.
# Libraries to probe with: /w/lib/NAME/libaudiocaps.so.1 or libicecaps.so.1.
set -uo pipefail
export DEBIAN_FRONTEND=noninteractive; . /etc/os-release; echo "=== $PRETTY_NAME"
apt-get update -qq > /dev/null 2>&1
apt-get install -y -qq --no-install-recommends gcc libc6-dev libasound2-dev valgrind gdb libc6-dbg libpulse0 libdbus-1-3 'libpipewire-0.3-0*' libxcb1 libudev1 > /tmp/apt 2>&1 || tail -3 /tmp/apt
dpkg-query -W -f='${Package} ${Version}\n' 'libasound2*' | grep -v dev
C=/tmp/conf; N=2000; mkdir -p $C
for i in $(seq -f %04g 0 $((N - 1))); do
  echo "g$i { @hooks [ { func load files [ \"$C/f$i.conf\" ] errors false } ] x { type hw card 99 } }"
  for k in 1 2 3; do echo "g$i.more$k { type hw card 99 }"; done > "$C/f$i.conf"
done > $C/alsa.conf
export ALSA_CONFIG_PATH=$C/alsa.conf DEBUGINFOD_URLS=
run() { local l="$1" bad=0 r; shift; : > /tmp/why; for _ in $(seq 100); do timeout 60 "$@" > /tmp/o 2>&1; r=$?; [ $r = 0 ] || { bad=$((bad + 1)); echo "exit $r $(grep -v '^ALSA lib' /tmp/o | head -1)" >> /tmp/why; }; done; echo "$l: $bad of 100 failed"; sort /tmp/why | uniq -c | sort -rn | head -5; }
trace() { local l="$1"; shift; for _ in $(seq 60); do timeout 120 gdb -batch -ex run -ex 'thread apply all bt 12' --args "$@" > /tmp/g 2>&1; grep -qE 'SIGABRT|SIGSEGV' /tmp/g && { echo "--- $l: where"; grep -E '^#|SIG|^Thread' /tmp/g | cut -c1-150 | head -70; return; }; done; echo "--- $l: no crash under gdb"; }
gcc -O1 -g /w/alsa-race.c -lasound -pthread -o /tmp/race
run openers /tmp/race openers $N; run save /tmp/race save $N
trace openers /tmp/race openers $N; trace save /tmp/race save $N
for m in openers save; do echo "--- valgrind, $m"; timeout 600 valgrind --fair-sched=yes --num-callers=12 /tmp/race $m 200 > /tmp/v 2>&1; grep -A24 -m2 'Invalid' /tmp/v | cut -c1-130; grep 'ERROR SUMMARY' /tmp/v; done
for d in /w/lib/*/; do l=$(basename "$d"); so=$(ls "$d"lib*caps.so.1); gcc -O1 -g -DPROBE -I/w/include /w/alsa-race.c "$so" -lasound -pthread -Wl,--allow-shlib-undefined -o "/tmp/app-$l" || continue
  export LD_LIBRARY_PATH="$d"; run "app's thread while $l probes" "/tmp/app-$l" app $N; trace "$l" "/tmp/app-$l" app $N; unset LD_LIBRARY_PATH; done
if [ "$ID" = ubuntu ]; then
  sed -i 's/^Types: deb$/Types: deb deb-src/' /etc/apt/sources.list.d/ubuntu.sources; apt-get update -qq > /dev/null 2>&1; apt-get install -y -qq dpkg-dev make autoconf automake libtool > /dev/null 2>&1
  cd /tmp && apt-get source -qq alsa-lib > /dev/null 2>&1; cd /tmp/alsa-lib-*/ || exit
  for s in address thread; do
    (mkdir -p "/tmp/b-$s" && cp -r . "/tmp/b-$s/src" && cd "/tmp/b-$s/src" && autoreconf -fi && ./configure --prefix="/tmp/b-$s/i" --disable-python --disable-topology --disable-ucm CFLAGS="-g -O1 -fsanitize=$s -fno-omit-frame-pointer" LDFLAGS="-fsanitize=$s" && make -j4 -C include && make -j4 -C src && make -C src install && make -C include install) > "/tmp/b-$s.log" 2>&1 || { tail -5 "/tmp/b-$s.log"; continue; }
    gcc -O1 -g -fsanitize=$s -I"/tmp/b-$s/i/include" /w/alsa-race.c -L"/tmp/b-$s/i/lib" -lasound -pthread -o "/tmp/race-$s"
    for m in openers save; do echo "--- $s checker, $m"; for _ in 1 2 3 4 5; do LD_LIBRARY_PATH="/tmp/b-$s/i/lib" ASAN_OPTIONS=detect_leaks=0 timeout 300 "/tmp/race-$s" $m 400 > /tmp/v 2>&1; grep -q 'ERROR: Addr\|WARNING: Thread' /tmp/v && break; done; grep -A44 -m1 'ERROR: Addr\|WARNING: Thread' /tmp/v | cut -c1-150; done
  done
fi
