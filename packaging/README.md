<!-- SPDX-License-Identifier: LGPL-2.1-or-later -->
<!-- Adapted from DisplayCaps v1.0.0 packaging/README.md: the bundle and its sandbox gate. -->
# Packaging IceCaps in Flatpak and Snap

IceCaps runs entirely inside your app's process, like the three libraries in it: no host service,
no daemon, no helper outside the sandbox. What it sees depends on the permissions your package
grants, and a missing permission never makes it fail: each library reports the layers it can't see
as `unknown` (reason `not_granted`) and names the permission and the fix in a finding, `SANDBOX_PERMISSION_MISSING` in all three when
a required permission is missing (InputCaps since 1.1.0; it had `SANDBOX_NO_INPUT_DEVICES` and
`SANDBOX_NO_GAMEPADS` before). Optional permissions show only in `environment.sandbox`.

- **Build** `libicecaps.so.1` and the `icecaps` command with `scripts/build-portable.sh`: an Ubuntu
  24.04 container, so they need glibc 2.34 or newer and run on the freedesktop 24.08 runtime and on
  core24. `target/portable/ubuntu-libs/` holds what a core24 snap must stage (the ALSA, PipeWire,
  PulseAudio and XCB client libraries the snap base lacks). IceCaps opens those at run time and isn't linked with
  them, so packaging tools don't find them: list them yourself
  ([`docs/consumers.md`](../docs/consumers.md#libraries-icecaps-needs-at-run-time)).
- **Flatpak:** [`flatpak/finish-args.yml`](flatpak/finish-args.yml), the union of the three
  libraries' templates, and a test app,
  [`flatpak/io.github.stealthx3.IceCapsProbe.yml`](flatpak/io.github.stealthx3.IceCapsProbe.yml)
  (lab only, not published).
- **Snap:** [`snap/snapcraft.yaml`](snap/snapcraft.yaml), the union of the three libraries' plugs. Copy its
  `environment` and `stage-packages` too: a core24 snap has to bring PipeWire's client modules, plugins and
  `client.conf`, and ALSA's configuration (`target/portable/snap-data/`), and the variables that point to them.

What each permission unlocks is each library's to say: see AudioCaps', DisplayCaps' and InputCaps'
`packaging/README.md` at the pinned tags; the templates keep their comments. In short:

| Library | Flatpak minimum | Flatpak full | Snap |
| --- | --- | --- | --- |
| DisplayCaps | `--socket=wayland`, `--device=dri` | `--socket=fallback-x11`, `--talk-name=org.gnome.Mutter.DisplayConfig` | `wayland`, `opengl`, `x11` (auto); `kernel-module-observe` |
| AudioCaps | `--socket=pulseaudio` | `--filesystem=xdg-run/pipewire-0:ro`, `--system-talk-name=org.bluez` | `audio-playback`, `pipewire` (auto); `alsa`, `hardware-observe`, `kernel-module-observe`, `bluez` |
| InputCaps | `--device=input` | — | `joystick`, `raw-input`, `hardware-observe`, `system-observe` |

What an app in a strict snap gets of the sound system, tested with PipeWire running (`docs/gates/1.0.md`):

| Connected | It can read | It can't read |
| --- | --- | --- |
| Nothing | displays and input devices by their own plugs | any sound server or output |
| `audio-playback` (auto) | the outputs, through PipeWire's PulseAudio side | PipeWire itself and WirePlumber |
| `pipewire` too | the outputs, PipeWire and WirePlumber | ALSA's devices and the driver |
| `alsa`, `hardware-observe`, `kernel-module-observe` too | ALSA's devices and the driver's parameters (the guest had no sound card, so only the sequencer's ports showed) | CEC: no snap interface grants it |

If PipeWire stays `unknown` with "Creation failed" although the plug is connected, the snap lacks the files above.

`--device=all` only for the opt-ins (DDC/CI, CEC, raw HID). Never require it for IceCaps' sake.

## The bundle's sandbox gate (P4)

Each library verified its own permissions in its own sandbox gate. `scripts/gate-sandbox.sh` checks
that the bundle carries them unchanged. 25 Dec 2026, the portable build of IceCaps 0.1.0 (AudioCaps
1.1.3, DisplayCaps 1.0.0, InputCaps 1.0.0):

- **Flatpak** (`lab-icecaps-main`, Debian 13, freedesktop 24.08, headless):
  - Replaying the three scenario fixtures (living room, desk, Deck) inside the sandbox gives
    byte-identical JSON to the host; the Python example, loading `libicecaps.so.1`, prints the same
    inside as on the host.
  - Live probes all succeed. With nothing granted: AudioCaps and DisplayCaps report
    `SANDBOX_PERMISSION_MISSING` with the permissions to add, InputCaps `SANDBOX_NO_INPUT_DEVICES`.
    With the template's minimum: DisplayCaps and InputCaps report nothing missing, AudioCaps names
    exactly the template's two "full" extras (`--filesystem=xdg-run/pipewire-0`,
    `--system-talk-name=org.bluez`). With the full set: nothing missing.
- **Snap** (`lab-icecaps-snap`, Ubuntu 24.04, core24, strict confinement; Debian 13 gives only
  partial confinement, so the snap half runs on Ubuntu):
  - The three scenario replays inside the strict snap are byte-identical to the host.
  - Live probes succeed with the auto-connected plugs and with every plug connected
    (`pipewire` has no slot on a guest without a desktop). With every plug connected AudioCaps still
    lists `audio-playback`, `pipewire` and `alsa`: the guest has no sound card and no sound server,
    so those plugs have nothing to reach; AudioCaps' own gate covers them with a sound server.
- `scripts/gate-sandbox.sh check` over both: **PASS** (every replay identical, every live probe a
  valid `icecaps-snapshot-v1`, confinement strict, the missing permissions named with nothing
  granted).

### Rerun, 31 Dec 2026: AudioCaps 1.1.3, DisplayCaps 1.1.0, InputCaps 1.1.0

The same gate on the portable build of PR #5's head `2a1f528`, whose `libicecaps.so.1` exports
exactly the headers' 85 functions (a version script from the headers; the examples gate checks the
list both ways):

- **Flatpak** (`lab-icecaps-main`): the three replays and the Python example inside the sandbox are
  identical to the host. With nothing granted, each library now raises the shared
  `SANDBOX_PERMISSION_MISSING`, InputCaps included. With the template's minimum, DisplayCaps and
  InputCaps report nothing missing, and AudioCaps still raises it for its optional extras, because
  AudioCaps 1.1.3 counts optional permissions (refinement C-03, fixed in its 1.1.4). With the full
  set, nothing is missing.
- **Snap** (`lab-icecaps-snap`, strict): the three replays are identical to the host. Live probes
  succeed with the auto-connected plugs and with every plug connected. AudioCaps still raises the
  code with every plug connected, because a headless guest's plugs have nothing to reach
  (refinement C-04, AudioCaps 1.1.4).
- `check` over both: **PASS**. The host reference files came from the Ubuntu guest; the replays are
  of fixtures, so they don't depend on the host.

### Rerun, 31 Dec 2026: AudioCaps 1.1.4, DisplayCaps 1.1.0, InputCaps 1.1.1

The portable build of `8f8f0ba` (icecaps#11), 86 exports, on both guests. The two AudioCaps findings above
are gone, and `check` now fails if a library raises `SANDBOX_PERMISSION_MISSING` where nothing
required is missing:

- **Flatpak:** replays and the Python example identical to the host. All three libraries raise the
  code with nothing granted; none does with the template's minimum, or with the full set.
- **Snap** (strict): replays identical. No library raises the code, with the auto-connected plugs or
  with every plug connected.
- `check` over both: **PASS**.

### Rerun, 31 Dec 2026: AudioCaps 1.1.5, DisplayCaps 1.1.1, InputCaps 1.1.2

The portable build of `42e7a77` on both guests, one after the other. `check` over both: **PASS**, with the
same results as the rerun above, strict confinement included. In the snap no library raised
`SANDBOX_PERMISSION_MISSING`, with the auto-connected plugs or with every plug connected.

### Rerun, 1 Jan 2027: AudioCaps 1.1.6, DisplayCaps 1.1.1, InputCaps 1.1.2

The portable build of `68f3bab` on both guests, one after the other. `check` over both: **PASS**, with the same results as
the rerun above.
