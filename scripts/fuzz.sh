#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# Adapted from DisplayCaps v1.1.0 scripts/fuzz.sh: IceCaps' targets and seeds, and a short run for CI.
# fuzz.sh — seed, run and summarise the cargo-fuzz targets (the options and scope JSON, the rules
# over the parts' JSON, and EDIDs in both libraries' parsers, which must agree). Needs cargo-fuzz and the nightly fuzz/rust-toolchain.toml names.
#   bash scripts/fuzz.sh short 60      # seed, then each target for 60 s, one by one, always with
#                                      # the same random seed, so a CI failure can be repeated
#   bash scripts/fuzz.sh seed && bash scripts/fuzz.sh start 3600   # lab: detached, all at once
#   bash scripts/fuzz.sh summary | stop
# Corpora, logs and crash artifacts stay under fuzz/ (git-ignored). A crash becomes a test in
# crates/icecaps-rules.
set -uo pipefail
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
cd "$(dirname "$0")/.."
TARGETS=(sections rules_json rules_edit edid_parity)
[ -n "${FUZZ_TARGETS:-}" ] && read -ra TARGETS <<<"$FUZZ_TARGETS"
F=fuzz
# Overflow checks and debug assertions stay on: no -O. An input over 10 s or 2 GB is a failure.
RUN=(-timeout=10 -rss_limit_mb=2048 -print_final_stats=1)

seed() {
  local d="$F/corpus/sections" i=0
  mkdir -p "$d" "$F/corpus/rules_json" "$F/corpus/rules_edit" "$F/corpus/edid_parity"
  cp parity/edid/*.bin "$F/corpus/edid_parity/"
  while IFS= read -r line; do i=$((i + 1)); printf '%s' "$line" > "$d/seed-$i"; done <<'SEEDS'
{}
{"audio":{"deadline_ms":0},"display":{"deadline_ms":0},"input":{"deadline_ms":0}}
{"audio":{"cec":true},"display":{"cec":true},"input":{"cec":true}}
{"audio":{"cec":true,"redact":false},"display":null,"input":false}
{"audio":{"cec":false},"display":true,"input":{"cec":"true"}}
{"audio":{"endpoint_classes":["hardware"]},"display":{"content":{"width":3840,"height":2160,"frame_rate_millihz":23976}}}
{"audio":{"cec":true,"cec":false,"x":"\u0000"},"video":{}}
[null]
SEEDS
  python3 - "$F" crates/icecaps-rules/tests/support/machine.json <<'PY'
import json, sys
f = sys.argv[1]
m = json.load(open(sys.argv[2]))
part = {k: json.dumps(v, separators=(",", ":")).encode() for k, v in m.items()}
none = b"null"
combos = {"all": ("audio", "display", "input"), "av": ("audio", "display", None), "ai": ("audio", None, "input"), "d": (None, "display", None)}
for name, ps in combos.items():
    open(f"{f}/corpus/rules_json/seed-{name}", "wb").write(b"\0".join(part[p] if p else none for p in ps))
open(f"{f}/corpus/rules_edit/seed-none", "wb").write(b"\0")
open(f"{f}/corpus/rules_edit/seed-three", "wb").write(bytes([5, 0, 17, 40, 0, 0, 90, 0, 12]))
PY
}

# The parsers fuzzed here must be the ones the bundle links.
pins() {
  local l a b
  for l in audiocaps displaycaps; do
    a="$(sed -n "s/^$l-parse = .*tag = \"\([^\"]*\)\".*/\1/p" Cargo.toml)"
    b="$(sed -n "s/^$l-parse = .*tag = \"\([^\"]*\)\".*/\1/p" "$F/Cargo.toml")"
    [ -n "$a" ] && [ "$a" = "$b" ] || { echo "fuzz: $l is ${b:-missing} in fuzz/Cargo.toml but ${a:-missing} in Cargo.toml" >&2; exit 1; }
  done
}
case "${1:-}" in short|build|start) pins ;; esac

crashes() { find "$F/artifacts/$1" -type f 2>/dev/null | wc -l; }

case "${1:-}" in
  short)
    secs="${2:?seconds}"; fail=0
    seed
    for t in "${TARGETS[@]}"; do
      mkdir -p "$F/logs" "$F/artifacts/$t"
      (cd "$F" && cargo fuzz run "$t" "corpus/$t" -- -seed=1 -max_total_time="$secs" "${RUN[@]}" \
        -artifact_prefix="artifacts/$t/") > "$F/logs/$t.log" 2>&1
      rc=$?
      if [ "$rc" = 0 ] && [ "$(crashes "$t")" = 0 ] && grep -q 'stat::number_of_executed_units' "$F/logs/$t.log"; then
        echo "$t: ok, $(awk '/stat::number_of_executed_units/ {print $2}' "$F/logs/$t.log") inputs in ${secs}s, $(grep -oE 'cov: [0-9]+' "$F/logs/$t.log" | tail -1)"
      else
        fail=1; echo "$t: FAILED (exit $rc)"
        # What went wrong first (the panic's message, the sanitizer's, or the compiler's), then the end
        # of the log without its raw stack addresses.
        grep -A2 -m3 -E 'panicked at|ERROR: |^error' "$F/logs/$t.log"
        grep -v -E '^#|^ +#[0-9]+ 0x' "$F/logs/$t.log" | tail -n 25
        # The input, so it can be turned into a test from the log alone.
        for a in "$F/artifacts/$t"/*; do [ -f "$a" ] && { echo "$a:"; head -c 1024 "$a" | od -An -tx1; }; done
      fi
    done
    [ $fail = 0 ] && echo "fuzz: CLEAN" || echo "fuzz: FAILURES"
    exit $fail
    ;;
  build) (cd "$F" && cargo fuzz build 2>&1 | tail -n 20; exit "${PIPESTATUS[0]}") && echo "fuzz build: ok" ;;
  seed) seed; for t in "${TARGETS[@]}"; do echo "$t: $(ls "$F/corpus/$t" | wc -l) seeds"; done ;;
  start)
    secs="${2:?seconds}"
    mkdir -p "$F/logs"
    date -u +%FT%TZ > "$F/logs/started"; echo "$secs" > "$F/logs/duration"
    for t in "${TARGETS[@]}"; do
      mkdir -p "$F/corpus/$t" "$F/artifacts/$t"
      # The whole subshell is redirected and detached, so the run survives the SSH session.
      (cd "$F" && exec setsid nohup cargo fuzz run "$t" "corpus/$t" -- -max_total_time="$secs" "${RUN[@]}" \
        -artifact_prefix="artifacts/$t/") < /dev/null > "$F/logs/$t.log" 2>&1 &
    done
    echo "started ${#TARGETS[@]} targets for ${secs}s"
    ;;
  summary)
    [ -f "$F/logs/started" ] && echo "started $(cat "$F/logs/started"), duration $(cat "$F/logs/duration")s"
    fail=0
    for t in "${TARGETS[@]}"; do
      log="$F/logs/$t.log"; n=$(crashes "$t")
      running=$(pgrep -f "release/$t " >/dev/null && echo running || echo stopped)
      execs=$(awk '/stat::number_of_executed_units/ {print $2}' "$log" 2>/dev/null)
      { [ "$n" -gt 0 ] || grep -qE 'ERROR: libFuzzer|panicked at' "$log" 2>/dev/null; } && fail=1
      # Stopped without final statistics means it never ran to the end.
      [ "$running" = stopped ] && [ -z "$execs" ] && fail=1
      echo "$t: $running, crashes=$n, inputs=${execs:-?}, $(grep -oE 'cov: [0-9]+' "$log" 2>/dev/null | tail -1)"
    done
    [ $fail = 0 ] && echo "fuzz: CLEAN" || echo "fuzz: FAILURES (see fuzz/artifacts, fuzz/logs)"
    exit $fail
    ;;
  stop) pkill -f "release/($(IFS='|'; echo "${TARGETS[*]}")) " && echo stopped || echo "nothing running" ;;
  *) sed -n '4,12p' "$0"; exit 2 ;;
esac
