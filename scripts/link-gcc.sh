#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# link-gcc.sh — the linker for this workspace (.cargo/config.toml). It runs cc unchanged, except for
# IceCaps' own cdylib: Cargo passes each linked library's `rustc-cdylib-link-arg` soname to that
# link as well, after IceCaps' own, and the last -soname wins. DisplayCaps and InputCaps 1.1.0 put
# theirs behind a `soname` feature that Cargo.toml turns off; AudioCaps 1.1.3 still passes
# libaudiocaps.so.1. For that one output this drops the libraries' sonames, so libicecaps.so
# carries libicecaps.so.1, and swaps rustc's export list for the headers' (below). The libraries'
# own build scripts stay untouched.
# The name ends in -gcc so rustc treats it as a gcc-style driver (it guesses from the name).
set -euo pipefail
expand() { for a in "$@"; do
  if [[ "$a" == @* && -f "${a#@}" ]]; then mapfile -t more < "${a#@}"; expand "${more[@]}"; else printf '%s\0' "$a"; fi
done; }
mapfile -d '' args < <(expand "$@")
out=""; prev=""
for a in "${args[@]}"; do [ "$prev" = -o ] && out="$a"; prev="$a"; done
if [[ "$(basename "$out")" == libicecaps*.so ]]; then
  # The exports, exactly: the functions the four headers declare (1.0 freezes the ABI). rustc's own
  # version script lists every #[no_mangle] symbol it links, a dependency's included; this one
  # replaces it and hides the rest. ICECAPS_RUSTC_EXPORTS=1 keeps rustc's list (to see a leak).
  map=""
  if [ "${ICECAPS_RUSTC_EXPORTS:-0}" != 1 ]; then
    inc="$(cd "$(dirname "$0")/../include" && pwd)"
    map="$out.exports.map"
    {
      echo "{ global:"
      for h in audiocaps:ac displaycaps:dc inputcaps:inc icecaps:icecaps; do
        grep -oE "\b${h#*:}_[a-z_0-9]+\(" "$inc/${h%%:*}.h" | tr -d '('
      done | sort -u | sed 's/^/  /; s/$/;/'
      echo "local: *; };"
    } > "$map"
  fi
  keep=()
  for a in "${args[@]}"; do
    case "$a" in
      -Wl,-soname,libaudiocaps.so.1|-Wl,-soname,libdisplaycaps.so.1|-Wl,-soname,libinputcaps.so.1) ;;
      -Wl,--version-script=*) if [ -n "$map" ]; then keep+=("-Wl,--version-script=$map"); else keep+=("$a"); fi ;;
      *) keep+=("$a") ;;
    esac
  done
  args=("${keep[@]}")
fi
exec "${ICECAPS_CC:-cc}" "${args[@]}"
