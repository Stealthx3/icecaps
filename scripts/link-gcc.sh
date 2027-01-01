#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# link-gcc.sh — the linker for this workspace (.cargo/config.toml). It runs cc unchanged, except that
# - anything that would link libpipewire, libpulse, libasound or libxcb gets stand-ins that open them, if they
#   are there, when IceCaps is loaded (crates/icecaps-ffi/syslibs/syslibs.c), so IceCaps also loads on a system without them;
# - IceCaps' own cdylib gets the headers' export list instead of rustc's (below). The libraries'
# sonames stay off that link because Cargo.toml turns their `soname` features off.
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
      -Wl,--version-script=*) if [ -n "$map" ]; then keep+=("-Wl,--version-script=$map"); else keep+=("$a"); fi ;;
      *) keep+=("$a") ;;
    esac
  done
  args=("${keep[@]}")
fi
# ICECAPS_SYSLIBS=linked links the four libraries as rustc asked; =trace names every call to a missing one. Both
# are for scripts/check-syslibs.sh.
if [ "${ICECAPS_SYSLIBS:-}" != linked ]; then
  keep=(); found=0
  for a in "${args[@]}"; do
    case "$a" in -lpipewire-0.3|-lpulse|-lasound|-lxcb|-lxcb-randr) found=1 ;; *) keep+=("$a") ;; esac
  done
  if [ $found = 1 ]; then
    src="$(cd "$(dirname "$0")/../crates/icecaps-ffi/syslibs" && pwd)"; trace=()
    [ "${ICECAPS_SYSLIBS:-}" != trace ] || trace=(-DICECAPS_SYSLIBS_TRACE)
    "${ICECAPS_CC:-cc}" -c -O2 -fPIC -Wall -Wextra -Werror -ffile-prefix-map="$src"=syslibs "${trace[@]}" "$src/syslibs.c" -o "$out.syslibs.o"
    "${ICECAPS_CC:-cc}" -c -fPIC "$src/stand-ins.S" -o "$out.stand-ins.o"
    args=("$out.syslibs.o" "$out.stand-ins.o" "${keep[@]}")
    # A function that isn't in the list must stop the build, not the app.
    [[ "$(basename "$out")" != libicecaps*.so ]] || args+=(-Wl,-z,defs)
  fi
fi
exec "${ICECAPS_CC:-cc}" "${args[@]}"
