<!-- SPDX-License-Identifier: LGPL-2.1-or-later -->
# Moving an app from the three libraries to IceCaps

For an app that loads AudioCaps, DisplayCaps and InputCaps today and should load IceCaps instead.
Written for IceFin Player 2.0, the first app to link IceCaps, from what its `feat/2.0-*` branches
really call (read at `feat/2.0-inputcaps`, 31 Dec 2026). It applies to any app that loads the
libraries at run time.

**In short:** load `libicecaps.so.1` where you loaded each of the three. Every `ac_*`, `dc_*` and
`inc_*` function you call is there, unchanged. Nothing else has to change. Probing once, and the cross-checks, are extras you can
adopt later.

## 1. What to load

IceFin already has the seam: every library loads through `src/icefin/suite/SuiteLibrary`. Configure
with

```
cmake … -DICEFIN_ICECAPS_SONAME=libicecaps.so.1 -DICEFIN_AUDIOCAPS_PINNED=ON
```

and `Suite::open(Library::AudioCaps | DisplayCaps | InputCaps)` all `dlopen` the one library.
Opening it three times with `RTLD_NOW | RTLD_LOCAL` is fine: the loader counts references, and
`dlsym` on any of the handles finds every library's functions. Each caller keeps its own symbol
table, its own context and its own lock (`probeLock()`), exactly as now.

| Today | With IceCaps |
| --- | --- |
| `libaudiocaps.so.1`, `libdisplaycaps.so.1`, `libinputcaps.so.1` | `libicecaps.so.1` (needs glibc 2.34; runs in the freedesktop 24.08 runtime and core24) |
| `fetch-audiocaps.sh` (1.1.6), `fetch-displaycaps.sh` (1.1.1), `fetch-inputcaps.sh` (1.1.2) | one archive: IceCaps' preview build (below), then its release, checked against its SHA-256, the same layout as DisplayCaps' archive (`lib/`, `include/`, `bin/`) |
| Three Flatpak modules and three permission sets | one module; the permissions are the union, in [`packaging/flatpak/finish-args.yml`](../packaging/flatpak/finish-args.yml) |

**System libraries:** IceCaps opens `libpipewire`, `libpulse`, `libasound` and `libxcb` itself and also loads without them.
If your package got them as dependencies of the single libraries, name them now
([consumers.md](consumers.md#libraries-icecaps-needs-at-run-time)).

### The preview build, until IceCaps 1.0 is released

A preview is the release archive built from a named commit by the manual workflow
[`.github/workflows/preview.yml`](../.github/workflows/preview.yml). It is not a release: there is no
tag and no GitHub release, and nothing is published. Its version reads
`1.0.0-preview.<run>.g<commit>` in `icecaps_version()`, `icecaps --version`, the combined snapshot's
`icecaps` and the file name (`icecaps-1.0.0-preview.<run>.g<commit>-linux-x86_64.tar.gz`), so
nobody takes it for 1.0. The layout is DisplayCaps' (`bin/icecaps`, `lib/libicecaps.so.1`,
`include/` with the four headers, `share/icecaps/schema`, `share/doc/icecaps`), and the run's
summary shows the SHA-256.

- **Who starts it.** Someone with write access to the repository (the coordinating session or the
  owner): `gh workflow run preview.yml -R Stealthx3/icecaps -f ref=<commit>`.
- **How long it's kept.** The artifact is kept **30 days**. A new run for the same commit gets a
  new run number, so a new name and a new SHA-256 (only the version string differs).
- **How the lab gets it.** Workflow artifacts can't be fetched anonymously: GitHub serves them only
  to a signed-in account, even for a public repository. So the guest doesn't download it. On the
  host, signed in with `gh`:

  ```bash
  gh run download <run-id> -R Stealthx3/icecaps -n icecaps-<version>-linux-x86_64 -D ~/icecaps-previews/<version>
  ```

  Keep that file on the host (not in a repository) for as long as IceFin pins it. Copy it into the
  guest with `icesuite lab put`. IceFin's fetch script for IceCaps then takes the local archive in
  place of `curl`, checks it against the pinned SHA-256 exactly as `fetch-displaycaps.sh` does, and
  unpacks it. Once IceCaps 1.0 is released, the same script switches to the release URL.

**The versions move too.** IceCaps holds AudioCaps **1.1.7**, DisplayCaps **1.1.2** and InputCaps
**1.1.2**. IceFin's 2.0 branch pins AudioCaps 1.1.6, DisplayCaps 1.1.1 and InputCaps 1.1.2, so moving to
IceCaps also moves the first two. Section 5 keeps those changes apart from the bundle.

## 2. The functions IceFin calls: all there

IceFin resolves 35 functions with `dlsym`. `libicecaps.so.1` exports exactly the functions its four
headers declare (86; the examples gate checks the list both ways), and all of IceFin's 35 are among
them. They are the libraries' own code, so they behave the same:

| Library | Functions IceFin calls |
| --- | --- |
| AudioCaps | `ac_abi_version`, `ac_schema_version`, `ac_last_error`, `ac_string_free`, `ac_context_new`, `ac_version`, `ac_probe`, `ac_snapshot_free`, `ac_snapshot_json`, `ac_can_play`, `ac_watch_new`, `ac_watch_fd`, `ac_watch_dispatch`, `ac_watch_free` |
| DisplayCaps | `dc_abi_version`, `dc_schema_version`, `dc_last_error`, `dc_string_free`, `dc_context_new`, `dc_context_new_fixture`, `dc_context_free`, `dc_probe`, `dc_snapshot_free`, `dc_snapshot_json`, `dc_snapshot_best_mode`, `dc_snapshot_can_show` |
| InputCaps | `inc_abi_version`, `inc_schema_version`, `inc_last_error`, `inc_string_free`, `inc_context_new`, `inc_probe`, `inc_snapshot_free`, `inc_snapshot_json`, `inc_version` |

**The carrier.** `ac_version` is there since AudioCaps 1.1.4, so `carrierFor()` reads the version and
keeps the carrier on, as with the single library. `-DICEFIN_AUDIOCAPS_PINNED=ON` no longer decides it,
but `lab-matrix.py` still asks for the flag.

Watches, fixture contexts, `ac_can_play`, `dc_snapshot_best_mode` and `dc_snapshot_can_show` work
on the same handles as before. IceCaps adds no watch of its own; keep `ac_watch_*`.

## 3. Probing once (optional)

IceFin probes each library at its own moment, with its own scope: one card's playback PCMs for the
ELD, the display fields with the content's frame rate for refresh matching, the pads for input. That
stays right with IceCaps, and needs no change.

Where one picture of the whole machine helps (the diagnostics report, the beta rows, a start-up
probe), `icecaps_probe` asks all three at once:

```c
icecaps_context  *ctx  = icecaps_context_new();
icecaps_snapshot *snap = icecaps_probe(ctx,
    "{\"audio\":{\"endpoints\":[\"alsa:card1/pcm3p\"]},"
    " \"display\":{\"fields\":[\"identity\",\"modes\",\"sink\",\"effective\",\"findings\"]},"
    " \"input\":{\"device_classes\":[\"gamepad\",\"joystick\"]}}",
    "{\"display\":{\"content\":{\"frame_rate_millihz\":23976}}}");
const ac_snapshot *a = icecaps_audio(snap);    /* the library's own handle: ac_can_play works on it */
const dc_snapshot *d = icecaps_display(snap);  /* dc_snapshot_best_mode, dc_snapshot_can_show */
char *links = icecaps_links_json(snap);        /* which display, sink and remote are one TV, … */
```

- **Scope and options** take one section per library, passed on unchanged. A missing or `null`
  section means that library's defaults; `false` leaves the library out of the probe.
- **The parts** are borrowed until `icecaps_snapshot_free`.
- **`icecaps_can_play(snap, audio_id, display_id, …)`** asks `ac_can_play` and
  `dc_snapshot_can_show` and joins their answers, with `display_id` NULL meaning the display
  `same_device` links to the audio endpoint. When none is linked, for example with two connected
  displays of one model, NULL answers `ICECAPS_UNKNOWN` (or `ICECAPS_NO`, if the sound alone can't play) and
  `display_id` is null in the reasons: pass the display the film plays on. It is the one call that replaces
  two of IceFin's.
- **Check each part for NULL,** and keep a context to one thread at a time; the rules are in `consumers.md`, under
  Threads. IceFin's own lock is more than enough.
- **One context per probe kind.** As with the libraries, don't share an IceCaps context with a
  single-library context for the same thing.

## 4. Options, CEC and versions

- **Options** are one object with `"audio"`, `"display"` and `"input"` sections. Each section is
  what that library takes today; IceFin's `{"deadline_ms":150}` for the watch and
  `{"content":{…}}` for DisplayCaps are unchanged.
- **CEC** runs in at most one library per probe. When more than one section sets `"cec": true`,
  IceCaps keeps the first of InputCaps, AudioCaps, DisplayCaps and turns it off in the others. The
  combined snapshot's `cec` says which: `{"library": "input", "turned_off": ["audio"]}`. IceFin asks
  for CEC nowhere today. If it ever wants AudioCaps' devices behind a sink (lip sync), it asks there
  only. This rule is IceCaps'; the single libraries' own probes are untouched.
- **Versions.**
  - The combined snapshot's `libraries` gives each library's `version`, `abi` and `schema`.
  - Without a combined probe: `icecaps_version()`, plus each library's own `dc_version()`,
    `inc_version()` and `ac_version()`.
  - `icecaps --version` prints the three pinned versions.
  - For the report's "separate libraries or IceCaps" line, `dlsym(handle, "icecaps_version")` tells
    them apart: it exists only in IceCaps.

## 5. Proving nothing changed

Compare in two steps, so a difference is either the bundle's or a library release's, never both
at once.

1. **The bundle against the same library versions.** Build IceFin twice, with the three single
   libraries at IceCaps' versions (AudioCaps 1.1.7, DisplayCaps 1.1.2, InputCaps 1.1.2) and with
   `ICEFIN_ICECAPS_SONAME`, and compare:
   - **Symbols.** Each `Api` resolves every function it wants: the same "missing functions" log
     line, and the same status. `nm -D --defined-only libicecaps.so.1` lists the 86.
   - **JSON.** On the same fixtures (`dc_context_new_fixture`, and AudioCaps' and InputCaps' fixture
     contexts), every `*_snapshot_json` IceFin parses must be **byte for byte** the same. IceCaps'
     examples gate shows this for the libraries' own examples, on their fixtures, in four languages;
     IceFin's comparison covers IceFin's scopes and options.
   - **Decisions.** IceFin's own suites give the same answers: unit, avsim-icefin, display_decisions,
     and the web parity check (`tests/icefin/web/parity.py`). That means the same carrier mode
     (section 2) and the Virtual AV decisions unchanged (161 of
     161, D57).
2. **The library releases.** Against IceFin's current pins (AudioCaps 1.1.6, DisplayCaps 1.1.1,
   InputCaps 1.1.2), the remaining differences should be exactly the last two rows. The rows above them are for an
   app that comes from older versions; take those between your versions and the ones your IceCaps holds
   (`icecaps --version`):

   | Release | What IceFin can see change |
   | --- | --- |
   | DisplayCaps 1.0.0 → 1.1.0 | Schema 1.1.0. Reserved HDMI latency values read as "not given". `permission_denied` is told apart from `not_granted`. CEC adapters are found through `/sys`. |
   | InputCaps `a4c3cbb` → 1.1.0 | **Only the version strings:** `inc_version()`, `library_version` and the schema version. `a4c3cbb` is the commit just before the release: it already has `inc_version`, `library_version`, the numeric CEC address, the Bluetooth address in upper case and the shared `SANDBOX_PERMISSION_MISSING`. |
   | InputCaps 1.1.0 → 1.1.1 | **Bluetooth controllers** that BlueZ carries over uhid (Bluetooth LE always; classic by default from BlueZ 5.74) go from virtual to physical. IceFin's `isVirtual`, and the origin its Controllers page and report show, change for them. Their `id` becomes stable across reconnects, so an id saved from an earlier version changes once. A remapper's pad that claims Bluetooth stays virtual. In a strict snap with only the `joystick` plug they still come out as virtual; `raw-input`, `hardware-observe` and `system-observe` fix that. Schema unchanged. InputCaps checked this with simulated pads; a real Bluetooth pad is still to be checked. |
   | AudioCaps 1.1.3 → 1.1.4 | `ac_version` exists, so `carrierFor()` goes by the version. With **two connected displays of one model**, both outputs report the model's sink key and no serial or connector (IceFin doesn't read `sink_key`). `SANDBOX_PERMISSION_MISSING` only for a required permission, and not in a snap with nothing to reach. Reserved HDMI latency values read as "not given". |
   | AudioCaps 1.1.4 → 1.1.5, InputCaps 1.1.1 → 1.1.2 | Only the version strings. The change is in their `capture` programs. |
   | AudioCaps 1.1.5 → 1.1.6 | Only the version strings. 1.1.6 stops a probe with PipeWire running from writing to freed memory, which could crash the app. |
   | DisplayCaps 1.1.0 → 1.1.1 | The version strings; and a replayed capture made with 1.1.1 shows its serials as `redacted-serial-1` instead of a hash. Live snapshots are the same. |
   | AudioCaps 1.1.6 → 1.1.7 | PulseAudio: **passthrough is `unknown`, with a reason, for an output whose formats the server doesn't list.** Before, it was known to have none. Over SSH with X11 forwarding, an X server that accepts the connection but never answers keeps PulseAudio `unknown` (`timeout`) in that app while the connection stays open, and a probe with `deadline_ms` 0 waits just as long. Before, it held up the whole probe. Crash fixes for apps with several threads. |
   | DisplayCaps 1.1.1 → 1.1.2 | In an X11 session whose server accepts only `XDM-AUTHORIZATION-1` (some XDMCP logins), the X11 facts are `unknown`, with a reason. Otherwise only the version strings. Crash fixes for X11 sessions. |

   Anything else is a regression to report.

## 6. What stays as it is

- **Development and nightly builds** keep the single libraries (D67). The seam switches per build.
- **Licence:** IceCaps is LGPL-2.1-or-later, like the three. Loading it at run time works as it does
  with them.
- **Sandboxes:** what each library reports in a Flatpak or snap is unchanged. IceCaps' sandbox gate
  checks the bundle carries them (`packaging/README.md`).
