<!-- SPDX-License-Identifier: LGPL-2.1-or-later -->
# Design notes: the bundle and the libraries' Windows values

Status: notes only, 31 Dec 2026, from DisplayCaps' and InputCaps' `1.2.0-dev` (DisplayCaps
`main`; InputCaps `feat/windows-devices-2`) and AudioCaps' held 1.2 (`main`). No code until
DisplayCaps and InputCaps release 1.2. IceCaps for Windows (1.1, in the README's "later" list)
is where this lands; these notes are what it needs from the bundle's side.

## 1. Pass-through needs nothing

The parts are the libraries' own JSON, byte for byte (`docs/design/P2-bundle.md`), and
`icecaps-snapshot-v1` types each part only as `object | null`. New values reach the app unchanged
and need no IceCaps release:

| Library | New in schema 1.2.0 (additive) |
| --- | --- |
| DisplayCaps | `DistroFamily` `windows`, `SessionKind` `windows`, `Sandbox` `app_container`, `ModeSource` `os`, `DriverDetail.version`; endpoint ids `win:…`; a `sink_key` correlation id |
| InputCaps | `windows`, `app_container`, unknown reason `no_session`, virtual origin `software`, correlation key `pnp_container`, `other_classes`, app APIs `raw_input`, `xinput`, `gaming_input` |
| AudioCaps (1.2, held) | `mm_device` and `pnp_device` correlation ids, `app_container` |

What IceCaps itself must keep true:

- **`libraries`** reports each part's schema as the library says it (`dc_schema_version()` and so
  on), so an app can tell 1.1.0 parts from 1.2.0 ones.
- **The combined schema stays loose about parts.** It must never copy a library's enums: that
  would make every additive library release a breaking IceCaps one.

## 2. The cross-checks: what reads an enum, and what a new value does

The rules (`crates/icecaps-rules`) compare strings, so an unknown value never panics; it fails to
match. That is the wanted default: no match, so `unknown`, or the link isn't made. Value by value:

| Rule input | Linux values read | On Windows | What to do |
| --- | --- | --- | --- |
| DisplayCaps `connector` | `hdmi`, `display_port`, `edp`, `lvds`, `dsi`, `virtual` | Same names from `DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY`, plus `Other(name)` for the rest | Nothing for the named ones. `Other` doesn't match, so the display isn't HDMI; right. |
| DisplayCaps `connector` `virtual` | A VM's virtual GPU, where TMDS evidence counts for `is_hdmi` and the Deck setup is only `likely` | An indirect display (Miracast, a streaming host's virtual monitor), not a VM | **Change when Windows lands:** read `virtual` together with `environment.distro_family`; on Windows don't use it as VM evidence. A streaming host's virtual monitor with an HDMI block must not make an HDMI display. |
| AudioCaps `transport` | `hdmi_dp`, `analog`, `usb`, `bluetooth` | The same, plus `spdif`, `network` | Nothing: anything other than `hdmi_dp` is "elsewhere" for *audio follows the picture*, which is right for S/PDIF and network sinks. |
| InputCaps `class` | `gamepad`, `keyboard`, `mouse`, `remote` | The same; a unit with several classes keeps the main one in `class` and lists the rest in `other_classes` | **Change when Windows lands:** the setup table counts `other_classes` too (a keyboard with a touchpad is a keyboard and a pointer). |
| Unknown reasons | any state other than `known` is missing | `no_session` (InputCaps), `not_exposed` (DisplayCaps' KMS) | Nothing. |
| Correlation `drm_connector` | joins display and HDMI audio when sink keys disagree | Not on Windows | Pairs on Windows rest on the sink key alone. Two monitors of one model then share a key (refinement C-05); see 3. |

## 3. The container id: a new join

InputCaps sets the shared form for Windows, and the other two libraries are to follow it:

```json
{"kind": "pnp_container", "id": "6f5c3a2e-1b4d-4c8e-9a7f-2d3e4f5a6b7c"}
```

The `id` is `DEVPKEY_Device_ContainerId`, lower case, without braces. The null container
`00000000-0000-0000-ffff-ffffffffffff` is never a key. Windows gives one container to everything in
one physical box: a monitor and its HDMI audio endpoint, a headset's audio and its buttons, a pad's
HID and its audio jack.

The proposal for IceCaps 1.1 (for Windows), in the same shape as the Bluetooth join:

- **Rule.** Items in two or more parts with an equal `pnp_container` id are one device: one
  `same_device` link per id, `matched`, every such endpoint and device a member. The evidence is
  "the same Plug and Play container in AudioCaps and InputCaps" plus the id. It isn't personal (a
  random GUID per box, the same in every app); the libraries' privacy notes decide if that changes.
- **Defence in depth.** IceCaps ignores the null container even if a library sends it, and ids
  are compared exactly as sent. The form is fixed as lower case without braces, so IceCaps doesn't
  normalise; a library that sends another form is a library bug, as the Bluetooth hash was.
- **With the sink key.** On Windows a display and its HDMI audio endpoint can be joined both by sink
  key and by container. A container match is stronger: it breaks the tie when two monitors of one
  model share a sink key (C-05). The pair rule then reads: same container → `matched`; same sink key
  with no container on either side → `matched` as today; same sink key but different containers →
  two devices, no link, and the evidence says why.
- **What the libraries must add.** InputCaps has the key (1.2.0-dev). AudioCaps (Windows on its held
  1.2) and DisplayCaps (1.2.0-dev) have no `pnp_container` yet. AudioCaps has `pnp_device` (the
  adapter or monitor instance id, partly redacted), which isn't a container. Request, through the
  coordinating session: both add `pnp_container` in InputCaps' form to every endpoint whose device
  has a container, by their 1.2.
- **Unit cases** as for Bluetooth: match across two and three parts; the null container; one side
  missing; two same-model monitors told apart by container.

## 4. The library itself on Windows

These are for IceCaps for Windows, not for the pass-through:

- `icecaps.dll` links the three libraries' FFI crates as on Linux. `scripts/link-gcc.sh` (soname and
  version script) is Linux only. On MSVC the exports come from `#[no_mangle]`, so the exact export
  list needs a `.def` file generated from the same four headers, and the examples gate checks it with
  `dumpbin /exports`.
- CEC stays at most one library per probe (C-22). Windows has no CEC API the libraries use, so it
  doesn't arise there yet.
- The Windows CI job builds and runs the unit tests and the parity runner. The scenario cross-checks
  need Windows fixtures from each library first.
