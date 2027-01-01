#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# provision.sh — idempotent setup of the build guest (lab-icecaps-main, from the suite's Rust image).
# Runs inside the guest only:  icesuite lab run 'bash scripts/provision.sh'
# Adds what the Rust image lacks: the PulseAudio and JACK headers AudioCaps' backends link and
# the DRM, Wayland and XCB headers DisplayCaps' link (the bundle links both; the
# parity runner replays AudioCaps fixtures in process), edid-decode for the oracle cross-check of
# the expected answers, and the toolchain rust-toolchain.toml pins.
set -euo pipefail
cd "$(dirname "$0")/.."
# A release visit builds several GB, and a full disk fails it half way with old results lying around.
# Old build output goes when less than 12 GB are free; everything here can be built again. The fuzz
# corpus and findings stay. Only in a virtual machine, never on a host.
free_gb() { df -BG --output=avail . | tail -1 | tr -dc 0-9; }
if [ "$(free_gb)" -lt 12 ] && systemd-detect-virt -q --vm; then
  before="$(free_gb)"
  rm -rf target fuzz/target ~/icecaps-sandbox-gate ~/live-compare.* ~/live-memory.* ~/live-sound.* ~/portable.tar ~/fp-results.tar
  echo "provision: removed old build output, $before -> $(free_gb) GB free"
  [ "$(free_gb)" -ge 12 ] || { echo "provision: only $(free_gb) GB free, a release visit needs 12" >&2; exit 1; }
fi
export DEBIAN_FRONTEND=noninteractive
need=()
for p in build-essential pkg-config git python3 libasound2-dev libpipewire-0.3-dev libspa-0.2-dev \
         libpulse-dev libjack-jackd2-dev libdbus-1-dev libclang-dev clang edid-decode \
         mono-mcs mono-runtime valgrind binutils python3-jsonschema \
         libdrm-dev libwayland-dev libxcb1-dev libxcb-randr0-dev libudev-dev podman; do
  dpkg -s "$p" >/dev/null 2>&1 || need+=("$p")
done
if [ "${#need[@]}" -gt 0 ]; then
  sudo apt-get update -qq
  sudo apt-get install -y -qq "${need[@]}" >/dev/null
fi
if ! command -v rustup >/dev/null && [ ! -x "$HOME/.cargo/bin/rustup" ]; then
  curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain none
fi
. "$HOME/.cargo/env"
rustup show active-toolchain >/dev/null 2>&1 || rustup toolchain install --profile minimal
grep -q 'cargo/env' "$HOME/.bashrc" || echo '. "$HOME/.cargo/env"' >> "$HOME/.bashrc"
rustc --version; edid-decode --version 2>/dev/null | head -1 || true; python3 --version
