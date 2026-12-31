# Changelog

All notable changes to IceCaps. The format follows Keep a Changelog; versions follow SemVer.

## [Unreleased]

### Fixed

- Two connected displays of one model: when an audio endpoint names only the model, it joins neither
  display. If the displays stated no serial, both audio outputs used to join the first one as
  `matched`. `audio_follows_picture` is then `unknown`, not a warning about another device, and
  the evidence passes on AudioCaps' reason (refinement C-05).

### Added

- A preview build: `.github/workflows/preview.yml`, started by hand for a named commit, builds the
  release archive (`scripts/package-release.sh`, DisplayCaps' layout) as a workflow artifact with
  its SHA-256, named `1.0.0-preview.<run>.g<commit>`, which `icecaps_version()` and
  `icecaps --version` report too. No tag, no release. `docs/migrating.md` says how the lab fetches it.

### Changed

- AudioCaps 1.1.4 and InputCaps 1.1.1. The combined snapshot reads all three versions from the
  libraries (`ac_version()` is new). The zruntime workaround and the linker wrapper's soname filter are
  gone, since AudioCaps declares the feature and has a `soname` feature of its own. The sandbox gate
  expects no `SANDBOX_PERMISSION_MISSING` from any library once the required permissions are granted.
- CEC runs in at most one library per probe (refinement C-22): when several options sections ask
  for it, IceCaps keeps the first of InputCaps, AudioCaps, DisplayCaps and turns it off in the
  others; the combined snapshot's new `cec` object says which.
- `libicecaps.so` exports exactly the functions the four headers declare: `scripts/link-gcc.sh`
  swaps rustc's export list for a version script built from the headers, and the examples gate
  checks the list both ways.
- DisplayCaps 1.1.0 and InputCaps 1.1.0, their refinement releases, from their tags on GitHub; the
  InputCaps folder copy is gone. Their `soname` feature is off, so their sonames stay off
  `libicecaps.so`'s link line. InputCaps is LGPL-2.1-or-later since 1.1.0 (NOTICE).
- The combined snapshot's `libraries` reports DisplayCaps' and InputCaps' versions from
  `dc_version()` and `inc_version()`; AudioCaps' still comes from the build-time record.
- CEC physical addresses are read as numbers in all three libraries.
- The sandbox gate requires `SANDBOX_PERMISSION_MISSING`, now shared by all three.

### Added

- `same_device` joins a Bluetooth device's AudioCaps endpoints and InputCaps devices by their
  address (or its hash), now that both libraries hash it in upper case.

- GitHub CI on pull requests and main: fmt, clippy, tests, the parity runner, cargo-deny, the
  edid-decode oracle check and the PII scans (`.github/workflows/ci.yml`).

- Packaging: Flatpak and snap permission templates (the three libraries' union), the portable build
  (`scripts/build-portable.sh`) and the bundle's sandbox gate (`scripts/gate-sandbox.sh`); the
  consumer guide (`docs/consumers.md`) and the 1.0 readiness page (`docs/RELEASE-1.0.md`).

- The cross-checks: same device, audio-video sync, audio follows the picture and whole setups in
  the combined snapshot's `links` (`crates/icecaps-rules`), and `icecaps_can_play`; scenario
  fixtures captured from icesuite-lab's living room, desk and Deck.

- The bundle: `libicecaps.so.1` carrying AudioCaps 1.1.3, DisplayCaps 1.0.0 and InputCaps 1.0.0's C
  APIs unchanged, `include/icecaps.h`, `icecaps_probe` and the combined snapshot
  (`icecaps-snapshot-v1`), the `icecaps` CLI, and examples in C, C++, Python and .NET.

- The repository: plan, decision log, vendored standards, devkit 1.2.0 pin, licence.
- The shared EDID parity vectors (`parity/`, set version 1) with expected answers from an
  independent reference decoder, and the runner that checks AudioCaps 1.1.3 and DisplayCaps 1.0.0
  against them.
- Set version 1.1: seven synthetic vectors (HDMI latency, truncated CTA block, missing extension,
  too short, bad header), and the accepted edid-decode differences with their reasons.
