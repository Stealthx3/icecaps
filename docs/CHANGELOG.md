# Changelog

All notable changes to IceCaps. The format follows Keep a Changelog; versions follow SemVer.

## [Unreleased]

### Fixed

- **Every probe on Linux with PipeWire running wrote to memory that was already freed** (AudioCaps 1.1.6). It happened
  when AudioCaps closed its PipeWire connection. In an app with several threads that could damage other data and
  crash the app, and each probe lost a little memory. Every preview build of IceCaps up to now has this fault, and
  so has every AudioCaps from 1.0.0 to 1.1.5. What a probe reports doesn't change.
- Replayed captures no longer join unrelated Bluetooth devices. Every library's `capture` numbers hardware
  addresses from the same placeholder, so the first device of each part matched, whatever it was. A
  numbered address now joins nothing, and the answer is `unknown` with the reason. Live snapshots were not
  affected.
- A latency or sync delay outside 0 to 500 ms, which HDMI can't state, counts as not given in `av_sync`.
  An extreme value could overflow. AudioCaps 1.1.4 never reports one.
- Two connected displays of one model: an audio output whose sink key fits both joins neither, and the
  answers say they can't tell (refinement C-05). Before, displays with no serial, or with the same
  filler serial, had both outputs joined to the first one as `matched`. `audio_follows_picture` is
  then `unknown`, not a warning about another device, and the evidence passes on AudioCaps' reason.

### Added

- The release workflow (`.github/workflows/release.yml`, `docs/RELEASE.md`): a version tag builds, checks and
  scans the archive and stops at a draft release for the owner to publish.
- Parity set 1.2: HDMI latency at the edges of its range, raw 251 and 1 (500 and 0 ms) and the reserved
  252 and 254 (not given). The reference decoder read reserved values as 502 to 506 ms, as the libraries
  once did; the expected values are now written by hand and the builder holds the decoder to them.
  `parity/README.md` says why interlaced latency isn't reported (refinement C-06).
- Fuzz targets for the scope and options JSON, for the cross-check rules, and for EDIDs in AudioCaps' and
  DisplayCaps' parsers, which must agree (`scripts/fuzz.sh`), a minute each on every pull request; and a test that tries every single change to a machine that has
  everything (25,704 of them).
- A preview build: `.github/workflows/preview.yml`, started by hand for a named commit, builds the
  release archive (`scripts/package-release.sh`, DisplayCaps' layout) as a workflow artifact with
  its SHA-256, named `1.0.0-preview.<run>.g<commit>`, which `icecaps_version()` and
  `icecaps --version` report too. No tag, no release. `docs/migrating.md` says how the lab fetches it.

### Changed

- zbus is 6.12.0, past RUSTSEC-2026-0752: a D-Bus service could deadlock. The libraries are only clients, so earlier
  builds aren't affected.
- AudioCaps 1.1.4 and InputCaps 1.1.1. **Three answers change for an app that uses IceCaps:**
  - **The sink key, with two connected displays of one model** (AudioCaps): both audio outputs now
    report the model's key (`HEC-a030`) instead of the first display's (`HEC-a030-<serial hash>`), and no
    connector. Settings an app stored under the old key aren't found in this setup; fall back to the
    user's choice, not to a guess. `same_device` joins neither output, so
    `icecaps_can_play` with a NULL `display_id` returns `ICECAPS_ERROR` ("no display is linked to …;
    name one"): pass the display's id. An app that always passes NULL sees this error only in that
    setup, and for outputs that aren't a display's, as before; the four examples show how to list
    the displays and pass a chosen one. One display of a model: nothing changes.
  - **`SANDBOX_PERMISSION_MISSING`** (AudioCaps): it now means the same in all three parts, a
    *required* permission is missing, so an app can show it as is. A Flatpak with only
    `--socket=pulseaudio`, and a snap on a machine with nothing to play on, no longer get it. Optional
    gaps stay in `environment.sandbox`.
  - **Bluetooth input devices that BlueZ carries over uhid** (InputCaps): physical instead of
    virtual, with a stable id. An id saved earlier for one changes once.
- All three versions in the combined snapshot come from the libraries (`ac_version()` is new). The
  zruntime workaround and the linker wrapper's soname filter are gone: AudioCaps declares the feature
  and has a `soname` feature of its own.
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
