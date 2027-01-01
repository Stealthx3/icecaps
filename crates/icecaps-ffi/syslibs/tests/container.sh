#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# container.sh [archive] — run by scripts/check-syslibs.sh in a throwaway Ubuntu container, with its files in /w, and by
# scripts/package-release.sh, which has only the packaged build ("archive"). First with none of the four libraries installed, then with all of them and PipeWire, its PulseAudio side and an X server running,
# then with each library moved away while the servers keep running.
set -uo pipefail
mode="${1:-all}"
L=/usr/lib/x86_64-linux-gnu; all=(libpipewire-0.3.so.0 libpulse.so.0 libasound.so.2 libxcb.so.1); fail=0
bad() { echo "  FAIL: $*"; fail=1; }
live() { local v="$1"; shift; LD_LIBRARY_PATH="/w/$v" timeout 120 /w/live "$@"; }
# Every value as one line, without the times and counters that differ between any two probes.
flat() { jq -r 'del(.. | .taken_at_ms?, .read_at_ms?, .generation?) | paths(scalars) as $p | "\($p | map(tostring) | join(".")) = \(getpath($p))"' "$1" | sort > "$1.txt"; }
probe() { live "$1" probe "$2" 2> "$2.err" && flat "$2" || bad "$1: the probe ended with an error: $(tail -2 "$2.err")"; }
part() { grep "^$1\." "$2.txt"; }
# What a probe says it knows or has read, and its findings. One line each: where, what, and the source it names.
known() { jq -r 'def claims($p): if type == "object" then (if (.state? | type) == "string" and .state != "unknown" then "\($p)\t\(.state) \(.value | tojson)\t\(.provenance.source | tojson)" else empty end),
      (if .code? and .severity? then "\($p)\t\(.severity) \([.endpoint?, .access_path?, .display?, .device?] | tojson) \([.evidence[]? | [.label, .value]] | tojson)\tfinding" else empty end), (to_entries[] | .key as $k | .value | claims($p + "." + $k))
    elif type == "array" then .[] | (if type == "object" then (.code? // .id? // .server? // .access_path? // .layer? // .method? // "" | tostring) else "" end) as $k | claims($p + "[" + $k + "]") else empty end;
  del(.. | .taken_at_ms?, .read_at_ms?, .generation?) | claims("")' "$1" | sort -u; }
timeouts() { jq '[.. | objects | select(.reason? == "timeout")] | length' "$1"; }
called() { sed -n 's/^syslibs: .* is missing: //p' "$1.err" | sort -u; }

echo "== none of the four installed"
[ $mode != archive ] && live linked load > /dev/null 2>&1 && bad "the linked build loads, so this container can't show anything"
live normal load && echo "  loads" || bad "doesn't load"

export DEBIAN_FRONTEND=noninteractive
apt-get update -qq > /dev/null 2>&1
apt-get install -y -qq --no-install-recommends jq > /dev/null 2>&1
ls $L/{libpipewire-0.3,libpulse,libasound,libxcb}.so.* 2>/dev/null && bad "one of the four is here already"
LD_LIBRARY_PATH=/w/normal /w/normal/icecaps probe > /dev/null || bad "the icecaps command"
probe normal /tmp/bare; echo "  $(wc -l < /tmp/bare.txt) values"
apt-get install -y -qq --no-install-recommends libasound2t64 libasound2-data libpipewire-0.3-0t64 libpulse0 libxcb1 pipewire \
  pipewire-bin wireplumber pipewire-pulse pulseaudio-utils xvfb xauth valgrind libc6-dbg > /tmp/apt.log 2>&1 || { tail -3 /tmp/apt.log; bad "packages"; }
export XDG_RUNTIME_DIR=/run/u HOME=/root DISPLAY=:7 XDG_SESSION_TYPE=x11; mkdir -p -m 700 /run/u
# -noreset: without it the server starts over when its last client leaves. It then drops whoever is just connecting, and it dies if
# libxcb is missing, which its keyboard setup needs.
Xvfb :7 -screen 0 1280x720x24 -noreset > /dev/null 2>&1 & x7=$!
pipewire > /dev/null 2>&1 & sleep 1; wireplumber > /dev/null 2>&1 & pipewire-pulse > /dev/null 2>&1 &
for _ in $(seq 50); do pactl info > /dev/null 2>&1 && break; sleep 0.2; done
pactl load-module module-null-sink sink_name=ice-null > /dev/null || bad "no test sink"
sleep 2

echo "== all four, with their servers"
echo "  sound cards: $(grep -c '\]:' /proc/asound/cards 2>/dev/null || true)"
probe normal /tmp/all
for want in 'audio.*ice-null' 'audio.*PulseAudio \(on PipeWire' 'audio.*pipewire-0' 'display'; do grep -qE "^$want" /tmp/all.txt || bad "not read: $want"; done
if [ $mode = archive ]; then
  echo "  $(wc -l < /tmp/all.txt) values"
  [ $fail = 0 ] && echo "container: PASS" || echo "container: FAIL"
  exit $fail
fi
probe linked /tmp/linked
diff /tmp/linked.txt /tmp/all.txt > /tmp/diff && echo "  $(wc -l < /tmp/all.txt) values, the same as the linked build's" || { bad "other answers than the linked build's"; head -20 /tmp/diff; }
# A display over TCP that wants a login cookie, as SSH's X11 forwarding gives an app one, with the same entry in .Xauthority as
# sshd writes. DisplayCaps opens that socket itself and hands it to libxcb. RANDR is in an answer only if X was read.
mkdir -p /tmp/forwarded /tmp/no-cookie; key="$(head -c 16 /dev/urandom | od -An -tx1 | tr -d ' \n')"
xauth -q -f /tmp/server-8 add unix:8 . "$key" 2> /dev/null; xauth -q -f /tmp/forwarded/.Xauthority add unix:8 . "$key" 2> /dev/null
Xvfb :8 -screen 0 1280x720x24 -noreset -auth /tmp/server-8 -listen tcp -nolisten unix -nolisten local > /tmp/x8.log 2>&1 & x8=$!
over_ssh() { local -x HOME=/tmp/forwarded DISPLAY=localhost:8 SSH_CONNECTION=x; "$@"; }
for _ in $(seq 50); do over_ssh live normal probe /tmp/tcp 2> /dev/null && grep -q 'RANDR 1\.' /tmp/tcp && break; sleep 0.2; done
grep -q 'RANDR 1\.' /tmp/tcp && echo "  a display over TCP with a cookie is read" || { bad "the display over TCP isn't read"; cat /tmp/x8.log; }
HOME=/tmp/no-cookie DISPLAY=localhost:8 live normal probe /tmp/tcp-no; grep -q 'RANDR 1\.' /tmp/tcp-no && bad "the display over TCP is read without a cookie, so this shows nothing about it"
descriptors() { # label, build, needles...
  local l="$1" o; shift; o="$(live "$1" descriptors "${@:2}" 2>&1)" && echo "  $l, $1 build: $o" || bad "$l, $1 build: $o"; }
for v in linked normal; do
  descriptors "a local display" $v ice-null 'RANDR 1.'; over_ssh descriptors "a display over TCP" $v ice-null 'RANDR 1.'
done
# First probes from eight threads at once, N times. XAUTHORITY isn't set here, and without glibc's per-thread cache
# damaged memory is noticed more often, so that this finds libraries that share something without a lock.
at_once() { # build, N
  local bad=0; : > /tmp/why
  for _ in $(seq "$2"); do GLIBC_TUNABLES=glibc.malloc.tcache_count=0 live "$1" threads ice-null 'RANDR 1.' > /tmp/o 2>&1 || { echo "exit $?: $(grep -v '^ALSA lib' /tmp/o | head -1)" >> /tmp/why; bad=$((bad + 1)); }; done
  echo "  first probes from eight threads, $1 build: $bad of $2 processes failed"; sort /tmp/why | uniq -c; [ $bad = 0 ]; }
at_once linked 300 || bad "first probes from eight threads, also in the linked build"
at_once normal 300 || bad "first probes from eight threads"
# Over SSH with X11 forwarding libpulse connects to the X server too.
echo "  the same over SSH:"
over_ssh at_once linked 300 || bad "first probes from eight threads over SSH, also in the linked build"
over_ssh at_once normal 300 || bad "first probes from eight threads over SSH"
# The same without luck: libXau may not be used by two threads at once (x11.c). The control must fail.
slow_x() { local what="$1"; shift; LD_LIBRARY_PATH=/w/normal timeout 120 env SLOW="$what" LD_PRELOAD=/w/x11.so "$@" > /tmp/o 2>&1; }
slow_x auth /w/x11 own 4; [ $? = 66 ] || bad "libXau: two connections at once weren't noticed, so this shows nothing"
slow_x auth /w/live threads 'RANDR 1.'; rc=$?
[ $rc = 0 ] && ! grep -q "libXau was asked" /tmp/o && echo "  libXau: not asked" || bad "libXau: $(grep Xau /tmp/o | tail -1) (exit $rc)"
over_ssh slow_x auth /w/live threads 'RANDR 1.'; rc=$?
grep -q "libXau was asked" /tmp/o || bad "libXau over SSH: not asked, so this shows nothing"
[ $rc = 0 ] && echo "  libXau over SSH: asked $(grep -c 'was asked' /tmp/o) times, never by two threads at once" || bad "libXau over SSH: $(grep Xau /tmp/o | tail -1) (exit $rc)"
# An X server that hangs up must not end the app with SIGPIPE (141). The control must show it.
/w/x11 hang-up /tmp/.X11-unix/X9 & hang=$!; sleep 1
DISPLAY=:9 slow_x write /w/x11 own 1; [ $? = 141 ] || bad "SIGPIPE: the X server's hanging up had no effect, so this shows nothing"
delayed() { grep -c 'write to the X server was delayed' /tmp/o; }
DISPLAY=:9 slow_x write /w/live probe /tmp/hung; rc=$?; n=$(delayed)
[ "$n" -gt 0 ] || bad "SIGPIPE: IceCaps wrote nothing to the X server that hangs up, so this shows nothing"
[ $rc = 0 ] && echo "  an X server that hangs up doesn't end the app ($n late writes)" || bad "an X server that hangs up ends the app (exit $rc)"
SSH_CONNECTION=x DISPLAY=:9 slow_x write /w/live probe /tmp/hung; rc=$?
[ "$(delayed)" -gt "$n" ] || bad "SIGPIPE over SSH: libpulse wrote nothing to the X server that hangs up, so this shows nothing"
[ $rc = 0 ] && echo "  nor over SSH ($(delayed) late writes)" || bad "an X server that hangs up ends the app over SSH (exit $rc)"
kill $hang
CHANGE='pactl load-module module-null-sink sink_name=ice-later > /dev/null' live normal watch ice-later && echo "  watching saw the new output" || bad "watching"
pactl unload-module "$(pactl list short modules | awk '/ice-later/ {print $1}')"; sleep 1
LD_LIBRARY_PATH=/w/normal /w/app && echo "  an app with its own four libraries keeps them" || bad "the app's own libraries"

# A process' first probe with the default time limits, while each of the four takes 300 ms to open (slow.c). Linked
# or opened when IceCaps is loaded, that's before the limits start. The tracing build opens them at the first
# call, inside the limits: it shows that this check can fail. Five tries, for a busy machine.
slow() { for _ in 1 2 3 4 5; do LD_AUDIT=/w/slow.so live "$1" first /tmp/first || return 2; [ "$(timeouts /tmp/first)" = 0 ] && grep -q ice-null /tmp/first && return 0; done; return 1; }
slow linked || bad "slow libraries: even the linked build runs out of time, so this shows nothing"
slow normal && echo "  slow libraries: the first probe has its whole time" || bad "slow libraries: $(timeouts /tmp/first) parts ran out of time"
slow trace; [ $? = 1 ] || bad "slow libraries: opening them inside the limits wasn't noticed, or the probe failed"
ms() { local a b; a=$(date +%s%N); for _ in $(seq 50); do live "$1" load; done; b=$(date +%s%N); echo $(((b - a) / 50000000)); }
echo "  loading: $(ms normal) ms, linked $(ms linked) ms"

# A probe from a library's constructor: without a time limit while the process starts, and with the default limits in
# a library opened later. (Without a limit the latter never returns, with or without these four: the new threads
# wait for the loader's lock, which that constructor holds. docs/consumers.md says so.)
none='{"audio":{"deadline_ms":0},"display":{"deadline_ms":0},"input":{"deadline_ms":0}}'
[ "$(EARLY="$none" LD_LIBRARY_PATH=/w/normal timeout -s KILL 60 env LD_PRELOAD=/w/early.so /w/live load 2>&1)" = "came back" ] \
  && [ "$(LD_LIBRARY_PATH=/w/normal timeout -s KILL 60 /w/live plugin /w/early.so 2>&1)" = "came back" ] \
  && echo "  a probe from a constructor comes back" || bad "a probe from a constructor"

grind() { # label, arguments of live
  local l="$1"; shift
  LD_LIBRARY_PATH=/w/normal timeout 900 valgrind --error-exitcode=9 --undef-value-errors=no --num-callers=20 --log-file="/tmp/$l.vg" /w/live "$@"; local rc=$?
  [ $rc = 0 ] && grep -q 'ERROR SUMMARY: 0 errors' "/tmp/$l.vg" && echo "  valgrind, $l: no invalid access" || { bad "valgrind, $l (exit $rc)"; grep -A14 -m3 'Invalid\|ERROR SUM' "/tmp/$l.vg" | head -50; }
}
grind all-there probe /tmp/vg 2
grep -q ice-null /tmp/vg || bad "valgrind's probe didn't reach PipeWire"
CHANGE='pactl load-module module-null-sink sink_name=ice-later > /dev/null' grind watching watch ice-later
pactl unload-module "$(pactl list short modules | awk '/ice-later/ {print $1}')"; sleep 1

without() { # libraries...
  echo "== without $*"; mkdir -p /gone; for f in "$@"; do mv "$L/$f"* /gone/; done
  live linked load > /dev/null 2>&1 && bad "the linked build still loads"
  live normal load || bad "doesn't load"
  /w/open /w/normal/libicecaps.so.1 || bad "opening it leaves an error behind"
  LD_LIBRARY_PATH=/w/normal /w/normal/icecaps probe > /dev/null || bad "the icecaps command"
  probe normal /tmp/miss; probe trace /tmp/trace
  diff <(part input /tmp/all) <(part input /tmp/miss) > /dev/null || bad "the input part changed"
  case " $* " in *libxcb*) ;; *) diff <(part display /tmp/all) <(part display /tmp/miss) > /dev/null || bad "the display part changed" ;; esac
  # Only what the library answers itself may change; a missing one must be named as not read, with a reason.
  for f in "$@"; do
    case $f in
      libpipewire*) want='^audio\.servers\.[0-9]*\.availability\.detail = Creation failed' ;;
      libpulse*) want='^audio\.servers\.[0-9]*\.availability\.detail = pa_mainloop_new failed' ;;
      libasound*) want="^audio\.routing\.default_playback\.detail = ALSA function 'snd_config_update_r' failed" ;;
      libxcb*) want='^display\.layers\.[0-9]*\.availability\.detail = X display' ;;
    esac
    grep -E -m1 "$want" /tmp/miss.txt | sed "s|^|  $f: |"; grep -qE "$want" /tmp/miss.txt || { bad "$f: its part isn't unknown with a reason"; diff /tmp/all.txt /tmp/miss.txt | grep -E 'state|reason|detail' | head; }
  done
  case " $* " in *libxcb*) # DisplayCaps hands the stand-in a socket it opened
    over_ssh descriptors "a display over TCP" normal 'X display localhost:8'
    # Afterwards, so that the server was still there: only when it accepts is the function called.
    over_ssh live trace probe /tmp/tcp-trace 2> /tmp/tcp-trace.err; grep -q 'is missing: xcb_connect_to_fd$' /tmp/tcp-trace.err || bad "a display over TCP: xcb_connect_to_fd wasn't called, so this shows nothing" ;;
  esac
  # Less may be known now, but nothing else: no wrong "no", nothing read from a missing library, no other findings.
  # Two things may be new, and are printed: without libpipewire, what the PulseAudio side says for itself where
  # PipeWire's own answer came first; without libxcb, the session's kind alone.
  known /tmp/all | cut -f1,2 | sort -u > /tmp/k.all; known /tmp/miss > /tmp/k.miss
  awk -F '\t' -v gone="$*" '
    NR == FNR {old[$1 FS $2]; next}
    ($1 FS $2) in old {next}
    gone ~ /^libpipewire[^ ]*$/ && $1 ~ /^\.audio\./ && ($3 ~ /"server":"pulseaudio"/ || $1 ~ /\.effective\[pulse_audio\]\.caps\.[a-z_]+$/) {print "  may be new: " $0; next}
    gone ~ /libxcb/ && $1 == ".display.environment.session" && $2 == "known {\"kind\":\"x11\"}" {print "  may be new: " $0; next}
    {print > "/tmp/k.new"}' /tmp/k.all /tmp/k.miss | cut -c1-300
  [ -s /tmp/k.new ] && { bad "known only without it:"; cut -c1-400 /tmp/k.new; }; rm -f /tmp/k.new
  [ -n "$(called /tmp/trace)" ] || bad "the tracing build named no call, so this shows nothing"
  echo "  called of it: $(called /tmp/trace | tr '\n' ' ')"
  called /tmp/trace | grep -xFf <(sed -nE 's/^[A-Z]+\((\w+), no_object\)/\1/p' /w/functions.h) && bad "a function that can't report an error was called"
  for p in audio display input; do echo "  $p: $(part $p /tmp/all | wc -l) values -> $(part $p /tmp/miss | wc -l)"; done
  live normal threads '' || bad "first probe from eight threads"
  live normal watch '' > /dev/null || bad "watching"
}
back() { mv /gone/* "$L/"; }
for m in "${all[@]}"; do without "$m"; back; done
without "${all[@]}"; grind all-missing probe /tmp/vg 2; back
kill -0 $x7 $x8 || bad "an X server ended on the way"
[ $fail = 0 ] && echo "container: PASS" || echo "container: FAIL"
exit $fail
