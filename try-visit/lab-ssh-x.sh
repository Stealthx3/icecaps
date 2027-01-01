#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# Main guest, after check-syslibs.sh: the eight-thread check inside a real SSH session with X11 forwarding. The guest connects
# to itself: an sshd of its own on localhost, as this user, with keys made here and deleted at the end. The X server wants a
# login cookie, so reading it is checked too. ssh -X (restricted) and ssh -Y (trusted).
# lab-ssh-x.sh [RUNS]   Packages that weren't there before go again. Results in ~/ssh-x, without the keys.
set -uo pipefail
n="${1:-300}"; S="${SYSLIBS:-$HOME/src/target/syslibs}"; W="$HOME/ssh-x"; rm -rf "$W"; mkdir -p "$W"; K="$(mktemp -d "$HOME/ssh-x-keys.XXXXXX")"
export DEBIAN_FRONTEND=noninteractive; fail=0; bad() { echo "  FAIL: $*"; fail=1; }
installed() { dpkg-query -W -f='${Package} ${db:Status-Abbrev}\n' | awk '$2 == "ii" {print $1}' | sort; }
installed > "$W/before"; had=0; [ -e "$HOME/.Xauthority" ] && { had=1; cp -p "$HOME/.Xauthority" "$K/had"; }
xv=; d=
clean() {
  [ -n "${m:-}" ] && pactl unload-module "$m" 2>/dev/null; systemctl --user stop pipewire.socket pipewire-pulse.socket pipewire-pulse wireplumber pipewire 2>/dev/null
  [ -n "$d" ] && kill "$d" 2>/dev/null; [ -n "$xv" ] && kill "$xv" 2>/dev/null
  rm -f "$HOME/.Xauthority"; [ $had = 1 ] && cp -p "$K/had" "$HOME/.Xauthority"; rm -rf "$K"
  installed | comm -13 "$W/before" - > "$W/added"; [ ! -s "$W/added" ] || sudo apt-get purge -y -qq $(cat "$W/added") > /dev/null 2>&1
  ls -d "$HOME"/ssh-x-keys.* 2>/dev/null && echo "  FAIL: keys left"; }
trap clean EXIT
sudo apt-get update -qq > /dev/null 2>&1
sudo apt-get install -y -qq --no-install-recommends xvfb xauth openssh-client openssh-server python3 pipewire pipewire-pulse wireplumber pulseaudio-utils > "$W/apt.log" 2>&1 || { tail -3 "$W/apt.log"; echo "ssh-x: FAIL (packages)"; exit 1; }
# AudioCaps asks libpulse only if a sound server runs, and only then does libpulse ask the X server.
export XDG_RUNTIME_DIR="/run/user/$(id -u)" DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$(id -u)/bus"
systemctl --user daemon-reload
systemctl --user start pipewire.socket pipewire-pulse.socket pipewire.service wireplumber.service pipewire-pulse.service
for _ in $(seq 50); do pactl info > /dev/null 2>&1 && break; sleep 0.2; done
m="$(pactl load-module module-null-sink sink_name=ice-null)" || bad "no test sink"
ssh-keygen -q -t ed25519 -N '' -C throwaway -f "$K/host"; ssh-keygen -q -t ed25519 -N '' -C throwaway -f "$K/user"; cp "$K/user.pub" "$K/allowed"
cat > "$K/sshd" <<C
Port 2222
ListenAddress 127.0.0.1
HostKey $K/host
AuthorizedKeysFile $K/allowed
PidFile none
StrictModes no
UsePAM no
PasswordAuthentication no
KbdInteractiveAuthentication no
X11Forwarding yes
C
/usr/sbin/sshd -D -e -f "$K/sshd" 2> "$W/sshd.log" & d=$!
xauth -q -f "$K/server" add :7 . "$(head -c 16 /dev/urandom | od -An -tx1 | tr -d ' \n')" 2>/dev/null
Xvfb :7 -screen 0 1280x720x24 -noreset -auth "$K/server" > "$W/xvfb.log" 2>&1 & xv=$!; sleep 2
cat > "$W/inside.sh" <<'I'
# Runs in the SSH session. inside.sh S W RUNS LABEL
S=$1; W=$2; n=$3; l=$4; fail=0
export XDG_RUNTIME_DIR="/run/user/$(id -u)" # as PAM sets it; this sshd does without
 bad() { echo "  FAIL: $l: $*"; fail=1; }
[ -n "${SSH_CONNECTION:-}" ] && [ -n "${DISPLAY:-}" ] && [ -z "${XAUTHORITY:-}" ] && [ -s "$HOME/.Xauthority" ] || bad "not a forwarded session with a cookie: DISPLAY=${DISPLAY:-} XAUTHORITY=${XAUTHORITY:-}"
echo "  $l: DISPLAY=$DISPLAY, a cookie in .Xauthority, XAUTHORITY not set"
export LD_LIBRARY_PATH="$S/normal"
timeout 120 "$S/live" probe "$W/$l.json" 2> "$W/$l.err" || bad "a plain probe ended with an error"
# What every probe must contain: the version of RANDR, which only the X server tells. To an untrusted client (-X) a server may
# refuse that extension; then the reason that names it, which also comes only after the connection was accepted.
x="$(python3 - "$W/$l.json" <<'P'
import json, re, sys
t = open(sys.argv[1]).read(); found = []
def walk(v):
    if isinstance(v, dict):
        if isinstance(v.get("detail"), str): found.append(v["detail"])
        v = list(v.values())
    if isinstance(v, list): [walk(x) for x in v]
walk(json.loads(t)["display"])
print(next(iter(re.findall(r"RANDR 1\.\d", t)), None) or next((d for d in found if d.startswith("RandR:")), None) or "no answer of the X server: %s" % [d for d in found if "X" in d][:3])
P
)"
echo "  $l: the X server's part: $x"
case "$x" in 'RANDR 1.'*) ;; RandR:*) [ "$l" = ssh-X ] || bad "RandR refused" ;; *) bad "X wasn't read" ;; esac
d="$(timeout 300 "$S/live" descriptors "$x" 2>&1)" && echo "  $l: $d" || bad "descriptors: $d"
b=0; : > "$W/$l.why"
for _ in $(seq "$n"); do GLIBC_TUNABLES=glibc.malloc.tcache_count=0 timeout 120 "$S/live" threads ice-null "$x" > "$W/o" 2>&1 || { echo "exit $?: $(grep -v '^ALSA lib' "$W/o" | head -1)" >> "$W/$l.why"; b=$((b + 1)); }; done
echo "  first probes from eight threads, $l: $b of $n processes failed"; sort "$W/$l.why" | uniq -c; [ $b = 0 ] || bad "eight threads"
SLOW=auth LD_PRELOAD="$S/x11.so" timeout 120 "$S/live" threads "$x" > "$W/o" 2>&1; rc=$?
a=$(grep -c 'was asked' "$W/o"); [ "$a" -gt 0 ] || bad "libXau not asked, so this shows nothing"
[ $rc = 0 ] && echo "  libXau, $l: asked $a times, never by two threads at once" || bad "libXau (exit $rc)"
exit $fail
I
for o in X Y; do
  env -u SSH_AUTH_SOCK DISPLAY=:7 XAUTHORITY="$K/server" timeout 1500 ssh "-$o" -F /dev/null -p 2222 -i "$K/user" -o IdentitiesOnly=yes -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile="$K/known" \
    -o ForwardX11Timeout=0 127.0.0.1 "bash '$W/inside.sh' '$S' '$W' $n ssh-$o" 2> "$W/ssh-$o.log"; rc=$?
  grep -vE '^(Warning: Permanently added|$)' "$W/ssh-$o.log" | head -5
  [ $rc = 0 ] || bad "the ssh -$o session ended with $rc"
done
[ $fail = 0 ] && echo "ssh-x: PASS" || echo "ssh-x: FAIL"; exit $fail
