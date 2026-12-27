# IceCaps 1.0 — readiness

Prepared 25 Dec 2026 for the owner's 1.0 gate. The version bump, the tag, the release through
icesuite-release, the GitHub repository and publishing are the owner's. Nothing here is released.

## Gates

| Phase | Gate | State | Evidence |
| --- | --- | --- | --- |
| P0 Parity vectors | Both libraries pass every vector, or each difference is a filed bug | Passed (21 vectors × 2 libraries, 0 differences; set 1.1), merged | `docs/gates/P0.md` |
| P1 Back-port | AudioCaps 1.3 passes its gates and every vector, ABI still 1 | **AudioCaps' session**, after refinement pass R1 (version 2 of the set comes with it) | — |
| P2 The bundle | The four examples print the same output through IceCaps as through the single libraries | Passed (10 fixtures × 4 languages; 21 fixtures byte-identical), merged | `docs/gates/P2.md` |
| P3 Cross-checks | Against the lab's living room, Deck and desk each check gives the expected answer, unknown where a profile lacks the data | Passed (5 fixtures, 27 rule cases), merged | `docs/gates/P3.md` |
| P4 1.0 | IceFin Player 2.0's branch links IceCaps in place of AudioCaps and its tests still pass | **IceFin Player's session**, once its readiness rules allow building IceCaps in; IceCaps' part (packaging, guide, this page) is ready | `packaging/README.md`, `docs/consumers.md` |

`cargo test` runs the parity runner, the rules, the bundle and the scenario tests (38);
`scripts/gate-examples.sh` the P2 gate; `python3 tools/parity/build.py --check` and
`tools/parity/oracle-check.sh` the vector set; `scripts/gate-sandbox.sh` the sandboxes. All in the
lab guest (VM Lab Standard).

## What 1.0 holds

- `libicecaps.so.1` (ABI 1): AudioCaps 1.1.3's, DisplayCaps 1.0.0's and InputCaps 1.0.0's C APIs
  unchanged (`ac_`, `dc_`, `inc_`), and 17 `icecaps_*` calls: contexts (live and fixture), one probe
  over all three, the parts as the libraries' own handles, the combined snapshot
  (`icecaps-snapshot-v1`), the links and `icecaps_can_play`.
- The cross-checks: same device, audio-video sync, audio follows the picture, whole setups.
- `icecaps`, the command: `probe`, `replay DIR`, `--version`.
- Headers (`icecaps.h` and the three libraries' own), examples in C, C++, Python and .NET,
  Flatpak and snap permission templates, the consumer guide.
- The shared EDID parity vectors (`parity/`, set 1.1) for AudioCaps' and DisplayCaps' CI.

## What waits on the owner

1. ~~**The GitHub repository**~~ done 26 Dec: `Stealthx3/icecaps` is public (row 76) and its CI
   runs on every pull request; the libraries' CI can fetch the parity vectors from it.
2. **The repository's `CLAUDE.md`**: auto mode blocked the session from writing it (row 76).
3. **The PII hooks**: auto mode blocked `icesuite pii install-hooks` in this repository; commits
   are gated by hand meanwhile.
4. **Refinement pass R1** (Wed 30 Dec) over the three libraries, with IceCaps as context (the
   soname leak, the run-time versions and the parity set are in its brief); its outcome may change
   the libraries' outputs the rules read.
5. **The 1.0 gate and the tag** `v1.0.0` (the version is 0.1.0 until then), and the release through
   icesuite-release, naming the three libraries' exact versions.

## Known limits in 1.0

- InputCaps comes from a `git archive` of its v1.0.0 commit (`34edfa1`); `Stealthx3/inputcaps` now
  holds that commit on main (CI fetches it from there), and the dependency becomes a one-line git
  dependency once its `v1.0.0` tag is pushed (the owner's).
- The lab kit's HDMI sinks carry a generic identity and its EDIDs no latency, so the living room's
  same-device and A/V-sync answers are `unknown` there by design; the real htpc capture and the unit
  cases cover the known paths.
- *Audio follows the picture* can't be told when the default sink is a virtual node (AudioCaps
  doesn't report its target) or no sound server is running.
- Through a VM the setups are `likely` at best (connector types are `virtual`).
- No bundle-level watch; Linux only (Windows is IceCaps 1.1).
- Wishes for the libraries and labkit gaps: `docs/REFINEMENTS.md`.
