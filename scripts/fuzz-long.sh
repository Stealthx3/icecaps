#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# fuzz-long.sh [SECONDS] — the long fuzz run before a release, in one command, on the host. Default an
# hour; every target runs that long, side by side, in lab-icecaps-main.
#   1. counts first: at most 3 other IceSuite guests running and 32 GB available, else it stops
#   2. starts the guest, counts again after ten seconds (another session may have started one too)
#   3. seeds and starts the targets (scripts/fuzz.sh), looks in once a minute, and stops waiting early
#      when they have all ended
#   4. copies logs, crashing inputs and corpus to build/fuzz-long/<start time>/ on the host
#   5. switches the guest off, also after an error or Ctrl+C
# Exit 0 only when every target ran to its end without a finding. Start it only when the lab is free
# for that long: it uses all four of the guest's cores.
set -uo pipefail
cd "$(dirname "$0")/.."
secs="${1:-3600}"
[[ "$secs" =~ ^[1-9][0-9]*$ ]] || { echo "usage: fuzz-long.sh [SECONDS]" >&2; exit 2; }
export SSH_AUTH_SOCK=
lab() { ${ICECAPS_LAB:-node ../icesuite-devkit/bin/icesuite.mjs lab} "$@"; }
SELF=lab-icecaps-main
others() {
  { virsh -c qemu:///system list --name; virsh -c qemu:///session list --name; } 2>/dev/null |
    grep -E '^lab-(ice|audiocaps|displaycaps|inputcaps)' | grep -vxc "$SELF"
}
available() { awk '/^MemAvailable:/ {print int($2 / 1048576)}' /proc/meminfo; }
n="$(others)"; gb="$(available)"
echo "fuzz-long: $n other IceSuite guests, $gb GB available"
[ "$n" -le 3 ] && [ "$gb" -ge 32 ] || { echo "fuzz-long: no room (needs at most 3 and 32 GB); not started" >&2; exit 3; }

out="build/fuzz-long/$(date -u +%Y%m%dT%H%M%SZ)"; mkdir -p "$out"
started=0
finish() {
  local rc=$?
  trap - EXIT INT TERM
  if [ "$started" = 1 ]; then
    # What was found leaves the guest first, whatever happened before.
    lab exec 'bash scripts/fuzz.sh stop >/dev/null 2>&1; cd ~/src/fuzz && mkdir -p logs artifacts corpus && tar -czf ~/fuzz-long.tar.gz logs artifacts corpus' > /dev/null 2>&1 &&
      lab pull /home/lab/fuzz-long.tar.gz "$out/" > /dev/null 2>&1 &&
      tar -C "$out" -xzf "$out/fuzz-long.tar.gz" && echo "fuzz-long: results in $out" ||
      { echo "fuzz-long: could NOT copy the results out of the guest" >&2; rc=1; }
    lab down > /dev/null 2>&1
    if virsh -c qemu:///system list --name 2>/dev/null | grep -qx "$SELF"; then
      echo "fuzz-long: $SELF is STILL RUNNING; switch it off" >&2; rc=1
    else echo "fuzz-long: $SELF is off"; fi
  fi
  exit "$rc"
}
trap finish EXIT
trap 'exit 130' INT TERM

started=1
lab up > "$out/lab.log" 2>&1 || { echo "fuzz-long: the guest didn't start ($out/lab.log)" >&2; exit 1; }
sleep "${ICECAPS_RECOUNT:-10}"
n="$(others)"
[ "$n" -le 3 ] || { echo "fuzz-long: $n other guests now; giving the place up" >&2; exit 3; }
version="$(sed -n 's/^ *CARGO_FUZZ_VERSION: //p' .github/workflows/ci.yml)"
lab run "command -v cargo-fuzz >/dev/null || [ -x ~/.cargo/bin/cargo-fuzz ] || { . ~/.cargo/env; cargo install -q --locked cargo-fuzz@$version; }
  bash scripts/fuzz.sh build && bash scripts/fuzz.sh seed && bash scripts/fuzz.sh start $secs" 2>&1 | tee -a "$out/lab.log" | grep -E '^(fuzz|started|[a-z_]+: )' || true
grep -q "^started " "$out/lab.log" || { echo "fuzz-long: the targets didn't start:" >&2; tail -15 "$out/lab.log" >&2; exit 1; }

end=$((SECONDS + secs + 300))   # five minutes for the last inputs and the statistics
while [ "$SECONDS" -lt "$end" ]; do
  sleep "${ICECAPS_POLL:-60}"
  lab exec 'bash scripts/fuzz.sh summary' > "$out/summary.txt" 2>/dev/null
  grep -q 'inputs=' "$out/summary.txt" && ! grep -q ': running' "$out/summary.txt" && break
done
grep -E '^[a-z_]+: |^started' "$out/summary.txt"
grep -qx 'fuzz: CLEAN' "$out/summary.txt" && ! grep -q ': running' "$out/summary.txt" && exit 0
exit 1
