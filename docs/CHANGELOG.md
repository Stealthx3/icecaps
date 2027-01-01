# Changelog

All notable changes to IceCaps. The format follows Keep a Changelog; versions follow SemVer.

## [Unreleased]

## [1.0.0] - DATE

First release, Linux only. The C ABI (`libicecaps.so.1`, ABI 1) and the combined snapshot schema
(`icecaps-snapshot-v1`) are stable from here: additions only until a major version. The release notes are in
`docs/release-notes/v1.0.0.md`.

### Added

- **The bundle:** `libicecaps.so.1` carries AudioCaps', DisplayCaps' and InputCaps' C APIs unchanged and exports
  exactly the functions the four headers declare. `include/icecaps.h` adds 17 `icecaps_*` calls.
- **One probe:** `icecaps_probe` over all three with one scope and one options object, and the combined
  snapshot: the libraries' versions, their JSON byte for byte, and the links. CEC runs in at most one
  library per probe; the snapshot's `cec` says which.
- **The cross-checks** in the snapshot's `links`: `same_device` (display, HDMI audio and CEC device; a
  Bluetooth device's audio and buttons), `av_sync`, `audio_follows_picture` and `setup`, each with its
  confidence and evidence; and `icecaps_can_play`.
- **What can't be told apart is not joined:** a sink key identifies a display only when exactly one connected
  display has it, a number that a capture gave a device identifies nothing outside that capture, and a
  delay HDMI can't state counts as not given.
- **Loads without the sound and X11 libraries:** `libpipewire`, `libpulse`, `libasound` and `libxcb` are opened if
  they are there, when IceCaps itself is loaded. Without one, only its part is `unknown`; the previews didn't load at all then. Packages must name
  the four as dependencies themselves (`docs/consumers.md`).
- **The `icecaps` command:** `probe`, `replay DIR`, `--version`.
- **Examples** in C, C++, Python and .NET, Flatpak and snap permission templates, the consumer guide
  (`docs/consumers.md`) and the guide for moving from the single libraries (`docs/migrating.md`).
- **The shared EDID parity vectors** (`parity/`, set 1.2, 23 vectors), which AudioCaps' and DisplayCaps' parsers
  must read identically, with expected answers from an independent decoder checked against edid-decode.
- **Tests:** scenarios captured from icesuite-lab, every single change to a machine that has everything, fuzz
  targets (also both EDID parsers against each other), and the gates for examples and sandboxes.

### Fixed since the previews

- **Every probe on Linux with PipeWire running wrote to memory that was already freed** (AudioCaps 1.1.6). It happened
  when AudioCaps closed its PipeWire connection. In an app with several threads that could damage other data and
  crash the app, and each probe lost a little memory. Every preview build made with an older AudioCaps has this
  fault, and so has AudioCaps itself from 1.0.0 to 1.1.5. What a probe reports doesn't change.
- **The snap template** now brings the files PipeWire and ALSA need inside a strict snap. An app that copied the
  earlier one saw the sound system only through PipeWire's PulseAudio side. If you copied it, take the new
  `environment` and `stage-packages`.
- **The first probes of several threads at once could crash the app** in an X11 session (DisplayCaps 1.1.2), and over SSH
  with X11 forwarding (AudioCaps 1.1.7). libXau, which finds the login cookie for the X server, isn't safe with
  several threads. DisplayCaps no longer uses it, and AudioCaps makes one such connection at a time. Every preview has this
  fault, and so have the two single libraries before these versions.
- **An X server that hung up during a probe could end the app** with `SIGPIPE`, or crash it (the same two releases).
- **Reading ALSA's configuration could crash the app** when another thread opened a sound card at that moment (AudioCaps 1.1.7).
- zbus is 6.12.0, past RUSTSEC-2026-0752: a D-Bus service could deadlock. The libraries are only clients, so the
  previews aren't affected.

### Answers that changed during the previews

For an app that used a preview, or one of the libraries before its refinement release:

- **The sink key, with two connected displays of one model:** both audio outputs report the model's key
  (`HEC-a030`) instead of the first display's (`HEC-a030-<serial hash>`), and no connector. Settings stored
  under the old key aren't found in this setup; fall back to the user's choice, not to a guess.
  `icecaps_can_play` with a NULL `display_id` then can't tell about the picture and asks for a display.
- **`icecaps_can_play` without an answer for the picture is `ICECAPS_UNKNOWN`,** or `ICECAPS_NO` when the sound alone can't
  play, with `display_id` null in the reasons if no display is linked. It was `ICECAPS_ERROR`. That is now only for a wrong
  call, which an unknown audio id always is. An unplugged display is unknown too.
- **The header says what it left open:** which calls may run at the same time, and that an app must check each part for NULL.
- **The snapshot's schema is open for additions,** as the three libraries' schemas are. Skip fields and kinds of link you
  don't know.
- **`SANDBOX_PERMISSION_MISSING`** means the same in all three parts: a *required* permission is missing.
- **Passthrough on a PulseAudio server** is `unknown`, with a reason, for an output whose formats the server doesn't list.
  It was reported as known to have none.
- **An X server that accepts only `XDM-AUTHORIZATION-1`** (some XDMCP logins) can't be read any more; its facts are `unknown`.
- **Bluetooth input devices that BlueZ carries over uhid** are physical instead of virtual, with a stable id.
  An id saved earlier for one changes once.
