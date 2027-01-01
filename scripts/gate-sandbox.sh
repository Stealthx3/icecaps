#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# Adapted from DisplayCaps v1.0.0 scripts/gate-sandbox.sh: the bundle instead of one library.
# P4 sandbox gate for the bundle. Each library verified its own permissions in its own sandbox gate;
# this checks that the bundle carries them unchanged inside a Flatpak and a strict snap:
#   - replaying the scenario fixtures inside the sandbox gives byte-identical JSON to the host;
#   - the Python example, loading libicecaps.so.1, prints the same inside as on the host;
#   - a live probe succeeds with nothing granted and with the template's permissions, and with
#     nothing granted each library raises SANDBOX_PERMISSION_MISSING.
# Uses the portable build (scripts/build-portable.sh, target/portable). Lab guest only:
#   icesuite lab run 'bash scripts/gate-sandbox.sh setup && bash scripts/gate-sandbox.sh flatpak'
#   the snap half on Ubuntu 24.04 (strict confinement needs Ubuntu's AppArmor; Debian gives partial):
#   icesuite lab put target/portable /home/lab/src/target -r snap   (LAB_ENV=lab.snap.env)
#   icesuite lab run -r snap 'SNAP=1 bash scripts/gate-sandbox.sh setup && bash scripts/gate-sandbox.sh snap'
#   then copy each guest's results together (~/icecaps-sandbox-gate) and run `check`.
set -euo pipefail
cd "$(dirname "$0")/.."
SRC="$PWD"
P="$SRC/target/portable"
W="$HOME/icecaps-sandbox-gate"
APP=io.github.stealthx3.IceCapsProbe
SNAPNAME=icecaps-probe
SCENARIOS="living-room desk deck"
OPTS='{"audio":{"deadline_ms":0},"display":{"deadline_ms":0},"input":{"deadline_ms":0}}'
mkdir -p "$W"

record() { # label, command...: the combined snapshot on stdout
  local label="$1"; shift
  if "$@" > "$W/$label.json" 2> "$W/$label.err"; then echo ok > "$W/$label.status"; else echo "exit:$?" > "$W/$label.status"; fi
  echo "$label: $(cat "$W/$label.status")"
}

cmd_setup() {
  if [ "${SNAP:-0}" = 1 ]; then
    # snapd, and the runtime libraries the host-side comparison run needs (the snap stages its own).
    sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq snapd apparmor python3 \
      libpipewire-0.3-0t64 libpulse0 libasound2t64 libxcb1 libdbus-1-3 >/dev/null
    sudo systemctl enable --now snapd.socket snapd.apparmor >/dev/null 2>&1 || true
    sudo snap wait system seed.loaded
    snap list core24 >/dev/null 2>&1 || sudo snap install core24 >/dev/null
    echo "confinement: $(snap debug confinement)"
  else
    sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq flatpak python3 >/dev/null
    flatpak --user remote-add --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
    flatpak --user install -y --noninteractive flathub org.freedesktop.Platform//24.08 >/dev/null
  fi
  echo "setup: done"
}

host_outputs() { # the host's answers, from the same portable build
  for sc in $SCENARIOS; do
    "$P/icecaps" replay "$SRC/tests/fixtures/scenarios/$sc" --options "$OPTS" > "$W/host-$sc.json"
    ICECAPS_LIB="$P/libicecaps.so.1" python3 "$SRC/examples/python/probe.py" "$SRC/tests/fixtures/scenarios/$sc" > "$W/host-$sc.py.txt"
  done
}

cmd_flatpak() {
  local B="$W/fp-build" R="$W/fp-repo"
  rm -rf "$B" "$R"
  host_outputs
  flatpak build-init "$B" "$APP" org.freedesktop.Platform org.freedesktop.Platform 24.08
  install -Dm755 "$P/icecaps" "$B/files/bin/icecaps"
  install -Dm755 "$P/libicecaps.so.1" "$B/files/lib/libicecaps.so.1"
  install -Dm644 "$SRC/examples/python/probe.py" "$B/files/share/icecaps/probe.py"
  mkdir -p "$B/files/share/icecaps/fixtures"
  for sc in $SCENARIOS; do cp -r "$SRC/tests/fixtures/scenarios/$sc" "$B/files/share/icecaps/fixtures/"; done
  # The template's minimum (packaging/flatpak/finish-args.yml).
  flatpak build-finish "$B" --command=icecaps --socket=wayland --device=dri --socket=pulseaudio --device=input >/dev/null
  flatpak build-export "$R" "$B" >/dev/null
  flatpak --user remote-add --if-not-exists --no-gpg-verify icecaps-local "$R"
  flatpak --user install -y --noninteractive --reinstall icecaps-local "$APP" >/dev/null
  for sc in $SCENARIOS; do
    record "fp-replay-$sc" flatpak run --command=icecaps "$APP" replay "/app/share/icecaps/fixtures/$sc" --options "$OPTS"
    flatpak run --command=python3 --env=ICECAPS_LIB=/app/lib/libicecaps.so.1 "$APP" \
      /app/share/icecaps/probe.py "/app/share/icecaps/fixtures/$sc" > "$W/fp-$sc.py.txt" 2> "$W/fp-$sc.py.err" || true
  done
  record fp-live-host "$P/icecaps" probe --options "$OPTS"
  record fp-live-none flatpak run --command=icecaps --nosocket=wayland --nodevice=dri --nosocket=pulseaudio --nodevice=input "$APP" probe --options "$OPTS"
  record fp-live-min flatpak run --command=icecaps "$APP" probe --options "$OPTS"
  record fp-live-full flatpak run --command=icecaps --socket=fallback-x11 --talk-name=org.gnome.Mutter.DisplayConfig \
    --filesystem=xdg-run/pipewire-0:ro --system-talk-name=org.bluez "$APP" probe --options "$OPTS"
}

cmd_snap() {
  local D="$W/snap-root"
  rm -rf "$D" "$W"/*.snap
  host_outputs
  mkdir -p "$D/meta" "$D/bin" "$D/lib" "$D/share/icecaps/fixtures"
  install -m755 "$P/icecaps" "$D/bin/icecaps"
  install -m755 "$P/libicecaps.so.1" "$D/lib/"
  for sc in $SCENARIOS; do cp -r "$SRC/tests/fixtures/scenarios/$sc" "$D/share/icecaps/fixtures/"; done
  cp -a "$P/snap-data/usr" "$D/"    # what the staged PipeWire and ALSA libraries read at run time
  local core=/snap/core24/current
  for l in "$P"/ubuntu-libs/*; do   # stage only what core24 lacks
    n="$(basename "$l")"
    [ -e "$core/usr/lib/x86_64-linux-gnu/$n" ] || [ -e "$core/lib/x86_64-linux-gnu/$n" ] || cp -L "$l" "$D/lib/"
  done
  python3 - "$SRC/packaging/snap/snapcraft.yaml" "$D/meta/snap.yaml" <<'PY'
import re, sys
body = open(sys.argv[1]).read().split("\nparts:")[0]   # snap.yaml = snapcraft.yaml without parts
body = re.sub(r"(?m)^\s*#.*\n", "", body)
open(sys.argv[2], "w").write(body + "architectures: [amd64]\n")
PY
  (cd "$W" && snap pack "$D" . >/dev/null)
  sudo snap remove --purge "$SNAPNAME" >/dev/null 2>&1 || true
  sudo snap install --dangerous "$W"/${SNAPNAME}_*.snap >/dev/null
  snap connections "$SNAPNAME" > "$W/snap-auto.connections"
  for sc in $SCENARIOS; do
    record "snap-replay-$sc" snap run --shell "$SNAPNAME" -c "\$SNAP/bin/icecaps replay \$SNAP/share/icecaps/fixtures/$sc --options '$OPTS'"
  done
  snap debug confinement > "$W/snap-confinement.txt"
  record snap-live-auto snap run "$SNAPNAME" probe --options "$OPTS"
  for plug in pipewire alsa hardware-observe kernel-module-observe bluez joystick raw-input system-observe; do
    sudo snap connect "$SNAPNAME:$plug" 2>>"$W/snap-connect.err" || echo "connect $plug failed" >> "$W/snap-connect.err"
  done
  snap connections "$SNAPNAME" > "$W/snap-full.connections"
  record snap-live-full snap run "$SNAPNAME" probe --options "$OPTS"
}

cmd_check() {
  python3 - "$W" "$SCENARIOS" <<'PY'
import json, os, sys
w, scenarios = sys.argv[1], sys.argv[2].split()
fails, lines = [], []
def ok(label):
    p = f"{w}/{label}.status"
    return os.path.exists(p) and open(p).read().strip() == "ok"
def snap(label):
    try:
        return json.load(open(f"{w}/{label}.json"))
    except Exception:
        return None
def codes(part):
    return sorted({f.get("code") for f in (part or {}).get("findings", [])})
for box in ("fp", "snap"):
    if not os.path.exists(f"{w}/{box}-replay-{scenarios[0]}.status"):
        fails.append(f"{box}: not run"); continue
    for sc in scenarios:
        same = ok(f"{box}-replay-{sc}") and open(f"{w}/{box}-replay-{sc}.json").read() == open(f"{w}/host-{sc}.json").read()
        lines.append(f"{box} replay {sc}: {'identical to the host' if same else 'DIFFERENT'}")
        if not same: fails.append(f"{box} replay {sc}")
    if box == "snap":
        conf = open(f"{w}/snap-confinement.txt").read().strip() if os.path.exists(f"{w}/snap-confinement.txt") else "unknown"
        lines.append(f"snap confinement: {conf}")
        if conf != "strict": fails.append(f"snap confinement is {conf}, not strict (run the snap half on Ubuntu: lab.snap.env)")
    live = ["fp-live-none", "fp-live-min", "fp-live-full"] if box == "fp" else ["snap-live-auto", "snap-live-full"]
    for l in live:
        s = snap(l)
        good = ok(l) and s is not None and s.get("schema") == "icecaps-snapshot-v1"
        # One shared code, for a missing required permission only (refinement C-03).
        sb = {p: [c for c in codes(s.get(p) if s else None) if c == "SANDBOX_PERMISSION_MISSING"] for p in ("audio", "display", "input")}
        lines.append(f"{l}: {'ok' if good else 'FAILED'}; sandbox findings {sb}")
        if not good: fails.append(l)
        if l == "fp-live-none" and good and not (sb["audio"] and sb["display"] and sb["input"]):
            fails.append("fp-live-none: each library should raise SANDBOX_PERMISSION_MISSING")
        # The template's minimum holds every required permission, and a connected plug with nothing to
        # reach isn't a missing one (refinement C-04), so nobody raises it here.
        if l in ("fp-live-min", "fp-live-full", "snap-live-full") and good and any(sb.values()):
            fails.append(f"{l}: no library should raise SANDBOX_PERMISSION_MISSING, got {sb}")
if os.path.exists(f"{w}/fp-{scenarios[0]}.py.txt"):
    for sc in scenarios:
        same = open(f"{w}/fp-{sc}.py.txt").read() == open(f"{w}/host-{sc}.py.txt").read()
        lines.append(f"fp python example {sc}: {'identical to the host' if same else 'DIFFERENT'}")
        if not same: fails.append(f"fp python {sc}")
for l in lines: print("  " + l)
print("gate-sandbox: " + ("PASS" if not fails else "FAIL: " + "; ".join(fails)))
sys.exit(1 if fails else 0)
PY
}

case "${1:-}" in
  setup) cmd_setup ;;
  flatpak) cmd_flatpak ;;
  snap) cmd_snap ;;
  check) cmd_check ;;
  *) sed -n '3,13p' "$0"; exit 2 ;;
esac
