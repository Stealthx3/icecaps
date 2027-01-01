# Wishes for the libraries (for the refinement passes)

What IceCaps would like from AudioCaps, DisplayCaps and InputCaps. IceCaps asks for none of it
during P3 (coordinator, 25 Dec): its rules work with what the libraries report today and answer
`unknown` where these are missing. Each entry says what, why, and what IceCaps does meanwhile.

Status after refinement pass R1 (30 Dec, `IceSuite/refinement/2026-12-30-caps.md`): DisplayCaps
1.1.0, InputCaps 1.1.0 and AudioCaps 1.1.4 carry their parts of wishes 1, 2, 4 and 7, and IceCaps
uses them. The table keeps the wishes as asked.

| # | Library | Wish | Why | Meanwhile |
| --- | --- | --- | --- | --- |
| 1 | all three | Set the soname so it applies only to the library's own cdylib (e.g. `cargo:rustc-link-arg-cdylib` scoped to the package), or document it for bundlers | Cargo passes each library's `rustc-cdylib-link-arg` soname to a bundle's link; `libicecaps.so` first came out as `libinputcaps.so.1` | `scripts/link-gcc.sh` drops the sonames from IceCaps' own link. **R1 (C-01):** DisplayCaps and InputCaps 1.1.0 have a `soname` feature, off in IceCaps, and AudioCaps 1.1.4 has one too, so the wrapper only sets the exports |
| 2 | all three | A run-time version call (`ac_version()`, …) | A bundle and apps could report the exact library versions inside without build-time constants | IceCaps records them at build time and checks them against `Cargo.lock`. **R1 (C-02):** `dc_version()` and `inc_version()` in 1.1.0, and `ac_version()` in AudioCaps 1.1.4, all used for the combined snapshot |
| 3 | AudioCaps | Report a virtual node's target endpoint (where `node:game_output` and similar end up) | *Audio follows the picture* needs the hardware the default sink feeds | `unknown` when the default sink is a virtual node |
| 4 | all three | One field name and form for an HDMI CEC physical address (AudioCaps: `link.physical_address` as a number; InputCaps: `remotes.cec.*.physical_address`) | The same-device check joins on it across libraries | IceCaps read each library's own form. **R1 (C-22):** InputCaps 1.1.0 gives a number like the others; the dotted form is no longer read |
| 5 | AudioCaps, DisplayCaps | Run IceCaps' parity set in CI from a pinned commit | Drift in the EDID parser copies fails the library's own build | Requested 25 Dec; AudioCaps queued, DisplayCaps after R1 |
| 6 | DisplayCaps | The EDID's physical size (or a handheld hint) | Through a VM every connector is `virtual`, so a handheld's panel can only be told by its 1280x800 mode; the Deck setup is `likely` there | The setup table counts eDP/LVDS/DSI or class `internal` as extra evidence |
| 7 | all three | One finding code for a missing sandbox permission (AudioCaps and DisplayCaps: `SANDBOX_PERMISSION_MISSING`; InputCaps: `SANDBOX_NO_INPUT_DEVICES`, `SANDBOX_NO_GAMEPADS`) | An app reading the bundle checks one code | IceCaps' sandbox gate accepted any `SANDBOX_*` code. **R1 (C-03):** one code in all three; the gate now requires it from each |
| 8 | AudioCaps | In a snap, tell a plug that isn't connected from one with nothing to reach (no sound card, no server) | With every plug connected, a headless guest still lists `audio-playback` and `alsa` as missing | Documented in `packaging/README.md` |
| 9 | AudioCaps, DisplayCaps | The reason `library_missing` for PipeWire, PulseAudio, ALSA and X11 when the library can't be opened, as AudioCaps has for JACK | IceCaps opens them at run time, and a missing one now reads "Creation failed", "pa_mainloop_new failed", "Function not implemented" or `service_not_running` | Described in `docs/consumers.md`. Not before AudioCaps 1.2.0 is out (coordinator, 1 Jan) |
| 10 | AudioCaps | In a snap, don't blame the confinement when PipeWire's own files are missing | "Creation failed" then asks for the `pipewire` plug although it is connected | `packaging/README.md` says what it means. Not before AudioCaps 1.2.0 is out (coordinator, 1 Jan) |
| 11 | AudioCaps, DisplayCaps, InputCaps | A probe without a time limit from a plugin's constructor should fail with an error instead of waiting forever | The libraries' threads wait for the loader's lock, and the caller waits for the threads | `docs/consumers.md` says not to do it |

## For icesuite-lab (labkit)

Found while capturing P3's scenarios on `lab-icesuite-lab-av` (coordinator's option (b), 25 Dec).

| # | Gap | What IceCaps did meanwhile |
| --- | --- | --- |
| L1 | No labkit command to run a command in, or copy files to and from, the av guest (`hw av exec`, `hw av put`, `hw av get`); its ssh helper is internal | Used the ssh endpoint `hw av status` prints (127.0.0.1:22222, the lab user) for the three capture binaries, their runs and the captures, under the device lock |
| L2 | No way to hold a scenario's devices still for a capture: `hw play` runs its timeline straight through, and `hw attach` doesn't take the stock USB devices (the desk's keyboard and mouse) | Played each scenario at `--speed 0.1` and captured in the window before its first change |
| L3 | The av guest has no sound server tools (`pw-dump`, `pactl` not installed), so the libraries read no default sink there | *Audio follows the picture* is `unknown` in all three scenario captures; the unit cases and the real htpc and workstation captures cover it |
