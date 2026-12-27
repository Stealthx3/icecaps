# IceCaps — Plan to 1.0

IceCaps is the bundle of the three caps libraries: AudioCaps, DisplayCaps and InputCaps in one
shared library (`libicecaps.so.1`), one header (`icecaps.h`) and one command (`icecaps`), plus the
cross-checks no single library can make. It never reads hardware itself; the three libraries probe,
and IceCaps composes their snapshots and links them.

The binding plan is the suite's component plan
(`IceSuite/plan/components/icecaps.md`, 29 Nov 2026, renumbered 24 Dec); its Decisions section is
binding and is copied into `docs/DECISIONS.md`. This file is the roadmap: phase tasks are
checkboxes, ticked in the same commit as the work.

**Readiness gates, not dates (owner, 24 Dec).** The plan's weeks are forecasts. Each phase ends at a
gate; nothing moves on until it passes. IceCaps 1.0 is ready when it is released, tested, through
its refinement pass and signed off by the owner. Refinement passes start only on a Wednesday:
pass 1 reviews AudioCaps, DisplayCaps and InputCaps together on Wed 30 Dec, before any feature
additions. Gates and releases are the owner's.

**Pinned libraries.** AudioCaps 1.1.3, DisplayCaps 1.0.0, InputCaps 1.0.0. An IceCaps release names
exactly these; a fix in any of them means a new IceCaps patch release the same day.

## P0 Parity vectors

The IceCaps repository, and the shared EDID set with expected answers, gathered from AudioCaps' and
DisplayCaps' fixtures and icesuite-lab's display profiles (only files already committed there).

- [x] 0.1 The repository, locally: `main`, public identity, plan, decisions, vendored standards, devkit 1.2.0 pin, licence (LGPL-2.1-or-later, as decided 29 Nov)
- [x] 0.2 `Stealthx3/icecaps` on GitHub (row 76): public, main pushed 26 Dec; changes go up as pull requests to the coordinating session, with CI (`.github/workflows/ci.yml`)
- [x] 0.3 Vector sources listed at pinned commits (`tools/parity/sources.json`) and exported with `git show` only
- [x] 0.4 Reference decoder for the expected answers, written from the specifications (`tools/parity/edid_facts.py`) and the facts schema (`parity/schema/`)
- [x] 0.5 The set built: `parity/edid/`, `parity/expected/`, `parity/manifest.json`; `build.py --check` clean in the lab guest (byte-identical rebuild from the exported sources)
- [x] 0.6 Expected answers cross-checked against `edid-decode` (`tools/parity/oracle-check.sh`): 13 vectors, 0 mismatches
- [x] 0.7 The runner (`icecaps-parity`): AudioCaps 1.1.3 and DisplayCaps 1.0.0 against every vector, with a negative control
- [x] 0.8 Every difference fixed in the expected answers (if the decoder was wrong) or filed as a bug in `parity/known-differences.tsv`: none found (0 differences in 14 x 2 runs)
- [x] 0.11 Set version 1.1: synthetic vectors for HDMI latency, a truncated CTA block, a missing extension, `too_short` and `bad_header` (coordinator, 25 Dec); both libraries pass all 21
- [x] 0.9 Requests through the coordinating session: AudioCaps' CI and DisplayCaps' CI run the pinned set (their repositories' work): sent 25 Dec; AudioCaps queued for the devkit session (vendors `parity/` until the GitHub repo exists), DisplayCaps parked until a session runs, after refinement pass R1
- [ ] 0.10 Gate: both libraries pass every vector, or each difference is a filed bug with its fix planned — evidence in `docs/gates/P0.md` (both pass every vector); the gate is the owner's

## P1 Back-port (AudioCaps 1.3) — AudioCaps' session

DisplayCaps' video additions carried into AudioCaps' EDID parser. It is a feature addition, so it
waits for refinement pass 1 (Wed 30 Dec); it is AudioCaps work, requested through the coordinating
session. IceCaps' part is the vectors it must pass.

- [ ] 1.1 Version 2 of the set: video facts (base timings, CTA video, HDR, DisplayID) with expected answers, for the back-port to pass
- [ ] 1.2 Gate (AudioCaps' session): AudioCaps 1.3 passes its own gates and every parity vector; its ABI version is still 1

## P2 The bundle

- [x] 2.1 The IceCaps crate linking the three libraries at their pinned versions into `libicecaps.so.1` (`crates/icecaps-ffi`; design in `docs/design/P2-bundle.md`)
- [x] 2.2 `icecaps.h`: includes `audiocaps.h`, `displaycaps.h` and `inputcaps.h` unchanged, plus the `icecaps_` calls
- [x] 2.3 `icecaps_context_new`, `icecaps_context_new_fixture`, `icecaps_probe` (one scope, one generation), `icecaps_audio`, `icecaps_display`, `icecaps_input`, `icecaps_links_json`, frees
- [x] 2.4 The combined snapshot schema, versioned like the libraries' (`icecaps-snapshot-v1`); the links section empty until P3
- [x] 2.5 The `icecaps` CLI: the combined report, as each library's CLI prints its own
- [x] 2.6 Pass-through tests: every single-library fixture gives byte-identical JSON through IceCaps (21 fixtures)
- [x] 2.7 Symbol check: only `ac_`, `dc_`, `inc_` and `icecaps_` exported, nothing from Rust's internals
- [x] 2.8 The C, C++, Python and .NET examples (copied from AudioCaps' set) call all three APIs through IceCaps
- [ ] 2.9 Gate: the four examples print the same output through IceCaps as through the single libraries, on the same fixtures — evidence in `docs/gates/P2.md` (all pass); the gate is the owner's

## P3 Cross-checks

- [x] 3.1 Same device: DisplayCaps' EDID identity and AudioCaps' sink key (*matched*), InputCaps' CEC devices by physical address
- [x] 3.2 Audio-video sync: the EDID's HDMI latency fields plus each hop; *known*, *estimated* or *unknown*
- [x] 3.3 Audio follows the picture: display output against the default audio endpoint
- [x] 3.4 Whole setups: Deck handheld, Deck docked, living room, desk, as fixed rules with their evidence
- [x] 3.5 `icecaps_can_play`: `ac_can_play` and DisplayCaps' `can_show` together, with both reasons
- [x] 3.6 Cross-check fixtures from icesuite-lab's scenarios; each check has a case whose answer must be *unknown* (captured on the shared av guest under labkit's lock, coordinator's option (b))
- [ ] 3.7 Gate (evidence in `docs/gates/P3.md`; the gate is the owner's): against icesuite-lab's standard scenarios (living room, Deck, desk) each cross-check gives the expected answer, and *unknown* where a profile lacks the data

## P4 1.0

- [x] 4.1 Packaging for Flatpak and Snap (templates, portable build, sandbox gate PASS: `packaging/README.md`)
- [x] 4.2 The consumer guide (`docs/consumers.md`); the 1.0 readiness page (`docs/RELEASE-1.0.md`)
- [x] 4.2b The Kotlin binding's shape for IceBreaker 2.0, agreed with the coordinating session; icesuite-desktop lands it in its 1.1
- [ ] 4.3 Release through icesuite-release — the owner's
- [ ] 4.4 Gate: IceFin Player 2.0's branch links IceCaps in place of AudioCaps and its tests still pass — IceFin Player's session, when its readiness rules allow building IceCaps in

## Testing (all phases)

Pass-through tests, the parity vectors (here and in AudioCaps' and DisplayCaps' CI from the same
pinned set), cross-check fixtures with *unknown* cases, the symbol check, and the usual library
gates: formatting, lint, tests, cargo-deny, SPDX headers, fuzzing new parsers through icesuite-lab's
harness. Everything builds and runs only in the lab guest (`scripts/lab.sh`).

## Later

- IceCaps for Windows (1.1), once AudioCaps 1.2, DisplayCaps 1.1 and InputCaps 1.1 for Windows are out.
- New cross-checks as the 2.0s ask for them.
