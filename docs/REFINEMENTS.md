# Wishes for the libraries (for the refinement passes)

What IceCaps would like from AudioCaps, DisplayCaps and InputCaps. IceCaps asks for none of it
during P3 (coordinator, 25 Dec): its rules work with what the libraries report today and answer
`unknown` where these are missing. Each entry says what, why, and what IceCaps does meanwhile.

| # | Library | Wish | Why | Meanwhile |
| --- | --- | --- | --- | --- |
| 1 | all three | Set the soname so it applies only to the library's own cdylib (e.g. `cargo:rustc-link-arg-cdylib` scoped to the package), or document it for bundlers | Cargo passes each library's `rustc-cdylib-link-arg` soname to a bundle's link; `libicecaps.so` first came out as `libinputcaps.so.1` | `scripts/link-gcc.sh` drops the three sonames from IceCaps' own link |
| 2 | all three | A run-time version call (`ac_version()`, …) | A bundle and apps could report the exact library versions inside without build-time constants | IceCaps records them at build time and checks them against `Cargo.lock` |
| 3 | AudioCaps | Report a virtual node's target endpoint (where `node:game_output` and similar end up) | *Audio follows the picture* needs the hardware the default sink feeds | `unknown` when the default sink is a virtual node |
| 4 | all three | One field name and form for an HDMI CEC physical address (AudioCaps: `link.physical_address` as a number; InputCaps: `remotes.cec.*.physical_address`) | The same-device check joins on it across libraries | IceCaps reads each library's own form (`icecaps-rules/src/paths.rs`) |
| 5 | AudioCaps, DisplayCaps | Run IceCaps' parity set in CI from a pinned commit | Drift in the EDID parser copies fails the library's own build | Requested 25 Dec; AudioCaps queued, DisplayCaps after R1 |
