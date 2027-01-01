# IceCaps 1.0 — readiness

Prepared 25 Dec 2026 for the owner's 1.0 gate, updated 1 Jan 2027. The version bump, the tag, the release through
icesuite-release, the GitHub repository and publishing are the owner's. Nothing here is released.

## Gates

| Phase | Gate | State | Evidence |
| --- | --- | --- | --- |
| P0 Parity vectors | Both libraries pass every vector, or each difference is a filed bug | Passed (23 vectors × 2 libraries, 0 differences; set 1.2); the tick is the owner's | `docs/gates/P0.md`, `docs/gates/1.0.md` |
| P1 Back-port | AudioCaps 1.3 passes its gates and every vector, ABI still 1 | **Not started**; it follows AudioCaps 1.2, which is held for a Windows hardware test. **The owner decides whether 1.0 waits for it** | — |
| P2 The bundle | The four examples print the same output through IceCaps as through the single libraries | Passed, rerun 1 Jan; the tick is the owner's | `docs/gates/P2.md`, `docs/gates/1.0.md` |
| P3 Cross-checks | Against the lab's living room, Deck and desk each check gives the expected answer, unknown where a profile lacks the data | Passed, rerun 31 Dec (6 fixtures, 40 rule cases); the tick is the owner's | `docs/gates/P3.md` |
| P4 1.0 | IceFin Player 2.0's branch links IceCaps in place of AudioCaps and its tests still pass | **IceFin Player's session**, after its 1.0.5. It has preview.15 (`1a5c64c`, with AudioCaps 1.1.6) and `docs/migrating.md` | `packaging/README.md`, `docs/consumers.md` |

`cargo test` runs the parity runner, the rules, the bundle and the scenario tests (55);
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

## What is left before 1.0

**The owner's**

1. Whether 1.0 waits for P1 (AudioCaps 1.3), and the P0, P2 and P3 ticks.
2. The 1.0 gate, the tag `v1.0.0` and the release, naming the three
   libraries' exact versions.
3. Not blocking: the repository's `CLAUDE.md`, which the coordinating session adds.

**IceFin Player's session:** the P4 gate.

**IceCaps' session**

1. The lab visit again, with AudioCaps 1.1.7 and DisplayCaps 1.1.2. The one on `98c34f2` found a crash when several threads
   probe first at once; both releases fix it. What the visit repeats is in `docs/gates/1.0.md`.
2. After it, a new preview from exactly that commit, for IceFin's comparison. preview.15 has neither fix.
3. The changelog's date, on the day of the gate.

The release checks, the hour of fuzzing included, are in `docs/gates/1.0.md`. They ran with AudioCaps
1.1.5; with 1.1.6 the examples, sandbox and new memory checks were run again, as that page says; with 1.1.7 they still have to be. The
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
