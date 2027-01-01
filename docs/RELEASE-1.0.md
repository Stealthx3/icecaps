# IceCaps 1.0 — readiness

Prepared 25 Dec 2026 for the owner's 1.0 gate, updated 1 Jan 2027. The version bump, the tag, the release through
icesuite-release, the GitHub repository and publishing are the owner's. Nothing here is released.

## Gates

| Phase | Gate | State | Evidence |
| --- | --- | --- | --- |
| P0 Parity vectors | Both libraries pass every vector, or each difference is a filed bug | Passed (23 vectors × 2 libraries, 0 differences; set 1.2); the tick is the owner's | `docs/gates/P0.md`, `docs/gates/1.0.md` |
| P1 Back-port | AudioCaps 1.3 passes its gates and every vector, ABI still 1 | **Not started**; it follows AudioCaps 1.2, which is held for a Windows hardware test. **The owner decides whether 1.0 waits for it** | — |
| P2 The bundle | The four examples print the same output through IceCaps as through the single libraries | Passed, last on `485bb67`; the tick is the owner's | `docs/gates/P2.md`, `docs/gates/1.0.md` |
| P3 Cross-checks | Against the lab's living room, Deck and desk each check gives the expected answer, unknown where a profile lacks the data | Passed, rerun 31 Dec (6 fixtures, 40 rule cases); the tick is the owner's | `docs/gates/P3.md` |
| P4 1.0 | IceFin Player 2.0's branch links IceCaps in place of AudioCaps and its tests still pass | **IceFin Player's session**, after its 1.0.5. **Open.** With preview.29 (`485bb67`) its comparison is clean, 857 answers, and its 198 unit tests pass; no run of the player itself with IceCaps is reported yet | `packaging/README.md`, `docs/consumers.md` |

`cargo test` runs the parity runner, the rules, the bundle and the scenario tests (58);
`scripts/gate-examples.sh` the P2 gate; `python3 tools/parity/build.py --check` and
`tools/parity/oracle-check.sh` the vector set; `scripts/gate-sandbox.sh` the sandboxes. The gates run in
the lab guest (VM Lab Standard); CI runs formatting, lint, tests, the vectors, cargo-deny and the PII
scans on every pull request.

**The tested combination.** The bundle is one link, so it holds one version of every crate the
libraries share, the one in IceCaps' `Cargo.lock`. The libraries' own gates may have run with others,
so IceCaps' gates, run on that lock, are what vouches for the bundle (refinement C-11). Take
the libraries' code through an IceCaps release or its lock, not by resolving the versions again.

## What 1.0 holds

- `libicecaps.so.1` (ABI 1): AudioCaps 1.1.7's, DisplayCaps 1.1.2's and InputCaps 1.1.2's C APIs
  unchanged (`ac_`, `dc_`, `inc_`), and 17 `icecaps_*` calls: contexts (live and fixture), one probe
  over all three, the parts as the libraries' own handles, the combined snapshot
  (`icecaps-snapshot-v1`), the links and `icecaps_can_play`.
- The cross-checks: same device, audio-video sync, audio follows the picture, whole setups.
- `icecaps`, the command: `probe`, `replay DIR`, `--version`.
- Headers (`icecaps.h` and the three libraries' own), examples in C, C++, Python and .NET,
  Flatpak and snap permission templates, the consumer guide.
- The shared EDID parity vectors (`parity/`, set 1.2) for AudioCaps' and DisplayCaps' CI.

## The owner's decision

**What a yes means**

1. **IceCaps 1.0.0 goes out** with AudioCaps 1.1.7, DisplayCaps 1.1.2 and InputCaps 1.1.2, for Linux on x86-64.
2. **The functions and the JSON format are a promise:** until 2.0, things are only added.
3. **It doesn't wait for AudioCaps 1.3** (P1), which waits for a hardware test on Windows.
4. **P0, P2 and P3 count as passed.**
5. **IceFin Player 2.0 (P4) needs an answer of its own.** The plan makes its test with IceCaps a part of 1.0. Its comparison is
   clean (all 857 answers are the same as the single libraries'), and its 198 unit tests pass with IceCaps. No run of the player itself
   with IceCaps is reported yet. Either 1.0.0 waits for that, or it goes out first and IceFin Player follows.
6. **What wasn't tested is acceptable:** the list below.

Then, in this order: the changelog gets the day's date, icecaps#20 is merged, CI passes on `main`, the tag `v1.0.0` is pushed, the workflow
makes a draft, and the draft is published. Tag and publishing each need the owner. Until the draft is published, nothing is public.

**What wasn't tested**

- Real sound cards, displays, TVs and Bluetooth devices with this build. The lab's are emulated or made up.
- Other systems than Debian 13 and Ubuntu 24.04. It should run from glibc 2.34 on.
- SSH from another computer, and a real desktop's X server. SSH went from a guest to itself, with a virtual X server.
- An X server that accepts a connection and never answers. It is described from reading the code.
- An output whose formats PulseAudio doesn't list. Only AudioCaps' own tests cover it.
- The last step of the release workflow, creating the draft. Only the first real tag shows it; if it fails, nothing is public.

## What is left before 1.0

**Not blocking:** the repository's `CLAUDE.md`, which the coordinating session adds.

**IceFin Player's session:** the P4 gate.

**IceCaps' session**

1. The changelog's date, on the day of the gate. The lab visit passed on `485bb67`, and preview.29 is built from it.
2. Once the draft exists: compare its library with the one the lab tested, as `docs/gates/1.0.md` did for the preview.

The release checks, the hour of fuzzing included, are in `docs/gates/1.0.md`. The fuzzing and
the comparison over live services ran with earlier versions of the libraries; that page says why they still count. The
release workflow is rehearsed on the version pull request, up to creating the draft; `docs/RELEASE.md` says what only the
first tag can show.

## Known limits in 1.0

- The lab kit's HDMI sinks carry a generic identity and its EDIDs no latency, so the living room's
  same-device and A/V-sync answers are `unknown` there by design; the real htpc capture and the unit
  cases cover the known paths.
- *Audio follows the picture* can't be told when the default sink is a virtual node (AudioCaps
  doesn't report its target) or no sound server is running.
- Not seen on real hardware, only in synthetic fixtures: two displays of one model, a Bluetooth device
  in two libraries, and a known A/V sync value.
- Two connected displays that can't be told apart join no audio output; the app has to ask the user.
- Through a VM the setups are `likely` at best (connector types are `virtual`).
- No bundle-level watch; Linux only (Windows is IceCaps 1.1).
- Wishes for the libraries and labkit gaps: `docs/REFINEMENTS.md`.
