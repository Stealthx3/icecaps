#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# live-sound.sh flatpak|snap — lab guest: probes through libicecaps.so.1 inside the sandbox while PipeWire,
# WirePlumber and pipewire-pulse run as the user's own services, as on a desktop, with a null sink as the output
# to find. One process probes 20 times with the default options (an app's case), on the host and inside.
# Flatpak on the main guest, then the snap on the snap guest (LAB_ENV=lab.snap.env), one guest at a time.
# Uses target/portable (scripts/build-portable.sh). The Flatpak half builds target/portable/probe-loop; take the
# folder to the snap guest with it, which has no compiler.
# Services and packages that weren't there before go again afterwards.
set -uo pipefail
box="${1:?flatpak or snap}"; cd "$(dirname "$0")/.."; SRC="$PWD"; P="$SRC/target/portable"
W="$(mktemp -d "$HOME/live-sound.XXXXXX")"; export DEBIAN_FRONTEND=noninteractive
export XDG_RUNTIME_DIR="/run/user/$(id -u)" DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$(id -u)/bus"
if [ ! -x "$P/probe-loop" ]; then
  cat > "$W/probe-loop.c" <<'C'
#include <stdio.h>
#include <stdlib.h>
#include "icecaps.h"
int main(int argc, char **argv) { /* N probes with the default options in one process; the last snapshot on stdout */
    int n = argc > 1 ? (int)strtol(argv[1], NULL, 10) : 1;
    icecaps_context *ctx = icecaps_context_new();
    if (!ctx) { fprintf(stderr, "context: %s\n", icecaps_last_error()); return 2; }
    for (int i = 0; i < n; i++) {
        icecaps_snapshot *s = icecaps_probe(ctx, NULL, NULL);
        if (!s) { fprintf(stderr, "probe: %s\n", icecaps_last_error()); return 3; }
        if (i == n - 1) { char *j = icecaps_snapshot_json(s); puts(j ? j : "null"); icecaps_string_free(j); }
        icecaps_snapshot_free(s);
    }
    icecaps_context_free(ctx);
    return 0;
}
C
  cc -std=c11 -Wall -I"$P" "$W/probe-loop.c" "$P/libicecaps.so.1" -o "$P/probe-loop" || { echo "sound: FAIL (no probe-loop)"; exit 1; }
fi
installed() { dpkg-query -W -f='${Package} ${db:Status-Abbrev}\n' | awk '$2 == "ii" {print $1}' | sort; }
installed > "$W/before"
echo "before: $(pgrep -u "$(id -u)" -x pipewire >/dev/null && echo 'pipewire runs' || echo 'no pipewire process')"
sudo apt-get update -qq >/dev/null 2>&1
sudo apt-get install -y -qq --no-install-recommends pipewire pipewire-pulse wireplumber pulseaudio-utils python3 > "$W/apt.log" 2>&1 || { tail -3 "$W/apt.log"; echo "sound: FAIL (packages)"; exit 1; }
systemctl --user daemon-reload
systemctl --user start pipewire.socket pipewire-pulse.socket pipewire.service wireplumber.service pipewire-pulse.service
for _ in $(seq 50); do pactl info >/dev/null 2>&1 && break; sleep 0.2; done
mod="$(pactl load-module module-null-sink sink_name=ice-null sink_properties=device.description=IceNull)"; sleep 2
pactl info | grep -E 'Server Name|Default Sink'; pactl list short sinks
run() { local l="$1"; shift; timeout 300 "$@" > "$W/$l.json" 2> "$W/$l.err"; echo $? > "$W/$l.rc"; }
run host env LD_LIBRARY_PATH="$P" "$P/probe-loop" 20
case "$box" in
  flatpak)
    APP=io.github.stealthx3.IceCapsSound; B="$W/build"
    flatpak build-init "$B" "$APP" org.freedesktop.Platform org.freedesktop.Platform 24.08
    install -Dm755 "$P/probe-loop" "$B/files/bin/probe-loop"; install -Dm755 "$P/libicecaps.so.1" "$B/files/lib/libicecaps.so.1"
    flatpak build-finish "$B" --command=probe-loop --socket=wayland --device=dri --socket=pulseaudio --device=input > /dev/null
    flatpak build-export "$W/repo" "$B" > /dev/null
    flatpak --user remote-add --if-not-exists --no-gpg-verify icecaps-sound "$W/repo"
    flatpak --user install -y --noninteractive --reinstall icecaps-sound "$APP" > /dev/null
    run none flatpak run --nosocket=wayland --nodevice=dri --nosocket=pulseaudio --nodevice=input "$APP" 20
    run min flatpak run "$APP" 20
    run full flatpak run --socket=fallback-x11 --talk-name=org.gnome.Mutter.DisplayConfig --filesystem=xdg-run/pipewire-0:ro --system-talk-name=org.bluez "$APP" 20
    flatpak --user uninstall -y --noninteractive "$APP" > /dev/null; flatpak --user remote-delete --force icecaps-sound ;;
  snap)
    D="$W/root"; NAME=icecaps-sound; mkdir -p "$D/meta" "$D/bin" "$D/lib"
    install -m755 "$P/probe-loop" "$D/bin/"; install -m755 "$P/libicecaps.so.1" "$D/lib/"
    cp -a "$P/snap-data/usr" "$D/"
    core=/snap/core24/current
    for l in "$P"/ubuntu-libs/*; do n="$(basename "$l")"
      [ -e "$core/usr/lib/x86_64-linux-gnu/$n" ] || [ -e "$core/lib/x86_64-linux-gnu/$n" ] || cp -L "$l" "$D/lib/"; done
    python3 - "$SRC/packaging/snap/snapcraft.yaml" "$D/meta/snap.yaml" <<'PY'
import re, sys
body = re.sub(r"(?m)^\s*#.*\n", "", open(sys.argv[1]).read().split("\nparts:")[0])
body = body.replace("icecaps-probe", "icecaps-sound").replace("bin/icecaps\n", "bin/probe-loop\n")
assert "bin/probe-loop" in body
open(sys.argv[2], "w").write(body + "architectures: [amd64]\n")
PY
    (cd "$W" && snap pack "$D" . > /dev/null); sudo snap install --dangerous "$W/${NAME}"_*.snap > /dev/null
    echo "confinement: $(snap debug confinement)"
    sudo snap disconnect "$NAME:audio-playback"; run none snap run "$NAME" 20
    sudo snap connect "$NAME:audio-playback"; run min snap run "$NAME" 20
    sudo snap connect "$NAME:pipewire" 2>> "$W/connect.err"; run pipewire snap run "$NAME" 20
    for plug in alsa hardware-observe kernel-module-observe bluez joystick raw-input system-observe pipewire; do sudo snap connect "$NAME:$plug" 2>> "$W/connect.err"; done
    run full snap run "$NAME" 20
    snap connections "$NAME" | grep -E 'audio-playback|pipewire'; cat "$W/connect.err" | cut -c1-160
    sudo snap remove --purge "$NAME" > /dev/null ;;
esac
pactl info > /dev/null 2>&1 && echo "the sound server still answers" || echo "SOUND SERVER GONE"
python3 - "$W" "$box" <<'PY'
import json, sys
w, box = sys.argv[1:]
bad = []
def read(l):
    rc = open(f"{w}/{l}.rc").read().strip()
    err = open(f"{w}/{l}.err").read().strip()
    try: d = json.load(open(f"{w}/{l}.json"))
    except ValueError: d = None
    if rc != "0" or d is None:
        bad.append(f"{l}: exit {rc}"); print(f"  {l}: exit {rc} {err[:300]}"); return None
    a = d["audio"]
    servers = {s["server"]: s["info"] for s in a["environment"]["servers"]}
    known = sorted(k for k, i in servers.items() if i["state"] == "known")
    sink = any("ice-null" in x["id"] for x in a["endpoints"])
    missing = "SANDBOX_PERMISSION_MISSING" in json.dumps(a)
    print(f"  {l}: 20 probes, exit 0; AudioCaps {d['libraries']['audiocaps']['version']}; servers read {known}; test sink {'read' if sink else 'not read'}; permission missing: {missing}")
    if err: print("    stderr:", err[:200])
    return known, sink, missing
r = {l: read(l) for l in ("host", "none", "min", "full") + (("pipewire",) if box == "snap" else ())}
def want(l, ok, what):
    if r[l] and not ok(*r[l]): bad.append(f"{l}: {what}")
want("host", lambda k, s, m: s and "pipe_wire" in k and "pulse_audio" in k, "should read PipeWire, its PulseAudio side and the sink")
want("none", lambda k, s, m: not s and not k and m, "should read no server and name the missing permission")
want("min", lambda k, s, m: s and "pulse_audio" in k and not m, "should read the sink through the PulseAudio socket")
want("full", lambda k, s, m: s and not m and "pipe_wire" in k, "should read the sink through PipeWire itself")
if box == "snap": want("pipewire", lambda k, s, m: s and "pipe_wire" in k and not m, "should read PipeWire with its plug")
if box == "snap" and r["full"]: print("  native PipeWire inside the snap:", "read" if "pipe_wire" in r["full"][0] else "NOT READ")
print("sound (" + box + "): " + ("PASS" if not bad else "FAIL: " + "; ".join(bad)))
sys.exit(bool(bad))
PY
rc=$?
pactl unload-module "$mod" 2>/dev/null
installed | comm -13 "$W/before" - > "$W/added"
if [ -s "$W/added" ]; then
  systemctl --user stop pipewire-pulse.socket pipewire.socket pipewire-pulse.service wireplumber.service pipewire.service 2>/dev/null
  xargs -a "$W/added" sudo apt-get purge -y -qq > "$W/purge.log" 2>&1 && echo "removed $(wc -l < "$W/added") added packages" || echo "packages left: $W/purge.log"
fi
exit $rc
