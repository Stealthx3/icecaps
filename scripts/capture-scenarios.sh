#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# capture-scenarios.sh — P3's scenario captures: icesuite-lab's living-room, desk and deck scenarios
# played on the shared av guest (lab-icesuite-lab-av, the only guest with the scenarios' audio
# devices), each captured by AudioCaps', DisplayCaps' and InputCaps' own `capture` commands at one
# moment, while every device of the scenario is present.
#
# Run it only through labkit's matrix, which holds the av guest's device lock for the whole run:
#   icesuite lab matrix --only scenario-captures        (lab-matrix.json)
# It uses labkit's own commands for the guest (hw av up/down/status, hw play, hw attach/detach) and
# the ssh endpoint `hw av status` prints for copying the three capture binaries in, running them
# and copying the captures out (labkit has no exec/put for the av guest; listed for icesuite-lab).
# Nothing is installed in the guest and its configuration is left as found: the Deck's speakers,
# a boot-time device, are attached for the Deck only and detached again; a guest this script
# started is shut down at the end. Captures land in build/captures/ (redacted by the capture
# commands); import them in the lab guest with scripts/import-scenarios.sh.
#
# Needs: build/capture-bin/{audiocaps,displaycaps,inputcaps} (built from the pinned tags in the lab
# guest) and the icesuite-lab checkout beside this repository (ICESUITE_LAB to override).
set -euo pipefail
cd "$(dirname "$0")/.."
LAB="${ICESUITE_LAB:-$PWD/../icesuite-lab}"
labkit() { node "$LAB/bin/labkit.mjs" "$@"; }
AV=lab-icesuite-lab-av
PORT="${ICESUITE_AV_PORT:-22222}"
KEY="${LAB_SSH_KEY:-$HOME/.ssh/id_ed25519.pub}"; KEY="${KEY%.pub}"
O=(-i "$KEY" -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR -o ConnectTimeout=5 -o IdentitiesOnly=yes -o IdentityAgent=none)
g() { ssh "${O[@]}" -p "$PORT" lab@127.0.0.1 "$@"; }
SPEED="${CAPTURE_SPEED:-0.1}"     # 0:05 of scenario time = 50 s: the window with every device present
OUT=build/captures
SCENARIOS="${SCENARIOS:-living-room desk deck}"

for b in audiocaps displaycaps inputcaps; do [ -x "build/capture-bin/$b" ] || { echo "capture: no build/capture-bin/$b" >&2; exit 2; }; done
if [ ! -d "$HOME/.local/state/icesuite-lab/locks/av.lock" ]; then
  echo "capture: run me through 'icesuite lab matrix --only scenario-captures' (it holds the av lock)" >&2; exit 2
fi
started=0
if ! labkit hw av status | grep -q ': running'; then labkit hw av up; started=1; fi
speakers=0
cleanup() {
  g 'rm -rf /var/tmp/icecaps' || true
  if [ "$speakers" = 1 ]; then labkit hw detach "$AV" deck-speakers || true; fi
  if [ "$started" = 1 ] || [ "$speakers" = 1 ]; then labkit hw av down || true; fi
}
trap cleanup EXIT

g 'mkdir -p /var/tmp/icecaps'
scp "${O[@]}" -P "$PORT" -q build/capture-bin/audiocaps build/capture-bin/displaycaps build/capture-bin/inputcaps lab@127.0.0.1:/var/tmp/icecaps/
missing="$(g 'cd /var/tmp/icecaps && for b in audiocaps displaycaps inputcaps; do ldd ./$b | grep "not found"; done' || true)"
if [ -n "$missing" ]; then echo "capture: the av guest lacks libraries the capture commands need (not installed; for icesuite-lab):" >&2; echo "$missing" >&2; exit 3; fi

rm -rf "$OUT"; mkdir -p "$OUT"
for sc in $SCENARIOS; do
  if [ "$sc" = deck ] && [ "$speakers" = 0 ]; then
    labkit hw attach "$AV" deck-speakers; speakers=1
    labkit hw av down; labkit hw av up
    g 'mkdir -p /var/tmp/icecaps'
    scp "${O[@]}" -P "$PORT" -q build/capture-bin/audiocaps build/capture-bin/displaycaps build/capture-bin/inputcaps lab@127.0.0.1:/var/tmp/icecaps/
  fi
  devices="$(awk '/^devices/{f=1;next} /^[a-z]/{f=0} f && NF' "$LAB/scenarios/$sc.txt" | wc -l)"
  log="$OUT/$sc.play.log"
  labkit hw play "$AV" "$sc" --speed "$SPEED" --out "$OUT/$sc.play.json" > "$log" 2>&1 &
  play=$!
  for _ in $(seq 1 240); do [ "$(grep -c '^  device ' "$log" || true)" -ge "$devices" ] && break; kill -0 "$play" 2>/dev/null || break; sleep 0.5; done
  [ "$(grep -c '^  device ' "$log" || true)" -ge "$devices" ] || { cat "$log" >&2; echo "capture: $sc: devices didn't come up" >&2; exit 4; }
  sleep 5   # let udev and the sound server settle
  t0=$(date +%s)
  g "cd /var/tmp/icecaps && rm -rf out-$sc && mkdir -p out-$sc && (for b in audiocaps displaycaps inputcaps; do ./\$b capture --out out-$sc/\$b --label $sc > out-$sc/\$b.log 2>&1 & done; wait)"
  echo "capture: $sc captured in $(( $(date +%s) - t0 )) s (window $(awk -v s="$SPEED" 'BEGIN{print 5/s}') s)"
  scp "${O[@]}" -P "$PORT" -q -r "lab@127.0.0.1:/var/tmp/icecaps/out-$sc" "$OUT/$sc"
  wait "$play" || { cat "$log" >&2; echo "capture: $sc: the scenario's own checks failed" >&2; exit 5; }
  grep -E '^play: ' "$log" | tail -2
done
echo "capture: done -> $OUT"
