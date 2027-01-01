# Using IceCaps from your application

IceCaps is AudioCaps, DisplayCaps and InputCaps in one library, plus the answers that need two of
them at once. This guide is about wiring it up. The libraries' own guides (their
`docs/consumers.md`) stay the reference for what each part reports; everything they say holds for
the same calls through IceCaps.

| You ship | Where it comes from |
| --- | --- |
| `libicecaps.so.1` | `scripts/build-portable.sh` (glibc 2.34 or newer; runs in the freedesktop 24.08 runtime and core24) |
| `icecaps.h`, `audiocaps.h`, `displaycaps.h`, `inputcaps.h` | `include/` (the three library headers are the libraries' own, unchanged) |
| The `icecaps` command (optional) | `target/portable/icecaps` |
| Permissions | `packaging/flatpak/finish-args.yml`, `packaging/snap/snapcraft.yaml` |

Inside: AudioCaps 1.1.7, DisplayCaps 1.1.2, InputCaps 1.1.2 (`icecaps --version`; the combined
snapshot's `libraries`). Licence: LGPL-2.1-or-later, like all three libraries (NOTICE).

## Libraries IceCaps needs at run time

For full answers the system, or your package, needs these four. IceCaps isn't linked with them: when it is
loaded itself, it opens each by exactly this name, if it is there. They are loaded at the same moment, and take as long,
as if they were linked.

| Library | Without it, this is `unknown` | Debian and Ubuntu package |
| --- | --- | --- |
| `libpipewire-0.3.so.0` | what PipeWire itself reports, WirePlumber | `libpipewire-0.3-0` (Ubuntu 24.04: `libpipewire-0.3-0t64`) |
| `libpulse.so.0` | what a PulseAudio server reports, PipeWire's PulseAudio side included | `libpulse0` |
| `libasound.so.2` | ALSA's devices, controls and default outputs | `libasound2` (`libasound2t64`) |
| `libxcb.so.1` | the displays as an X server reports them | `libxcb1` |

- **Without one, IceCaps still loads** and everything else is answered. The part that needs it is `unknown`, with a reason.
  The single libraries AudioCaps and DisplayCaps are linked with theirs and don't load without them.
- **Packagers: name them yourself.** Tools that read dependencies from the binary (`dpkg-shlibdeps`, `ldd`, RPM's generator)
  no longer find them. The freedesktop Flatpak runtime has all four; a core24 snap has to bring them
  ([`packaging/README.md`](../packaging/README.md)).
- On Debian and Ubuntu `libpulse` needs `libxcb` itself, so without `libxcb` PulseAudio's part is missing too.
- A library that doesn't have every function IceCaps uses, in the version it was built for, counts as missing.
- IceCaps decides once per process, when it is loaded. If a library is installed later, restart the app. An opened library
  stays open.
- Your app can link the same libraries for its own use; IceCaps never gets in between.
- IceCaps asks each library for its functions directly. A tool that replaces or traces functions of these four through
  `LD_PRELOAD` or the program's import table therefore doesn't see IceCaps' calls. Another copy of a library in
  `LD_LIBRARY_PATH` is used as before.
- The reasons are general for now ("Creation failed" for PipeWire, `service_not_running` for X11), so don't show them
  as "the sound server isn't running".

## X11 connections of your own

libXau, the system library that finds the login cookie for an X server, isn't safe when two threads use it at once, and
libxcb and libX11 ask it on every connection unless `XAUTHORITY` is set. Two connections at the same moment can damage
your app's memory. IceCaps doesn't use libXau in an ordinary session. Over SSH with X11 forwarding libpulse does, from one
thread at a time. IceCaps can't see your app's own connections. So if your app connects to an X server itself, have
`XAUTHORITY` set before the app starts, for example by its launcher or a wrapper script. Don't set it from inside: `setenv` isn't
safe either once other threads run. Otherwise, over SSH, don't connect during IceCaps' first probe.

**Over SSH with X11 forwarding, an X server that accepts the connection but never answers** keeps PulseAudio `unknown`
(`timeout`) in your app while that connection stays open, and a probe with `"deadline_ms": 0` waits just as long. So keep a
deadline there. Once the connection closes, the next probe tries again. This comes from reading the code; we haven't reproduced it.

An X server that accepts only `XDM-AUTHORIZATION-1`, as some logins over XDMCP do, can't be read; what it would say is
`unknown`, with a reason.

## When passthrough is unknown

For an output whose formats a PulseAudio server doesn't list, `passthrough` is `unknown`, with a reason. It isn't "none": don't
tell the user the output can't do it, and let them switch it on. An empty list that is `known` does mean none.

## Don't probe while a library is being opened

Don't probe or start a watch in the constructor of a library that is opened with `dlopen`, such as a plugin. IceCaps
works on threads of its own. They can't start before the constructor ends, because it holds the loader's lock. With the
default limits the call comes back after a second or two with little or nothing read; with `"deadline_ms": 0` it never comes back. Probe after the library is open. This isn't new in 1.0.0, and the single
libraries work the same way. A constructor that runs while the process starts may probe.

The same should hold for a destructor that runs in `dlclose`; that follows from how the loader works, and we haven't tried it.
So free your watches and contexts before you `dlclose` the library that uses them, not in its destructor: freeing a watch
waits for its thread, and that thread may be waiting for the loader's lock.

## Moving from a single library

A step-by-step guide for an app that loads the libraries at run time, written for IceFin Player 2.0, is
[`docs/migrating.md`](migrating.md).

Link `libicecaps.so.1` instead of `libaudiocaps.so.1` (or the other two) and include `icecaps.h`
(or keep including the library's own header, shipped beside it). Nothing else changes: the `ac_*`,
`dc_*` and `inc_*` calls are the libraries' own code, and the gate checks that each library's own
examples print byte-identical output through IceCaps.

- C and C++: `-licecaps` instead of `-laudiocaps`.
- Python (ctypes): load `libicecaps.so.1` where you loaded `libaudiocaps.so.1`.
- .NET: `DllImport("icecaps")`, or map the old name to `libicecaps.so` (`<dllmap>` on Mono).
- Kotlin (JNA): icesuite-desktop's binding, extended to `icecaps.h` in its 1.1 (package
  `io.github.stealthx3.icesuite.caps`: `IceCaps.live()` / `IceCaps.fixture(dir)`, `probe()` returning
  an `IceCapsSnapshot` with `linksJson()`, the parts' JSON, `canPlay()`; results as JSON text). It
  lives in icesuite-desktop's repository so every app shares it.

Use one library's context or IceCaps' context, not both for the same thing: each context has its
own probe thread and generations.

## The model

```c
#include "icecaps.h"

icecaps_context  *ctx  = icecaps_context_new();             /* or icecaps_context_new_fixture(dir) */
icecaps_snapshot *snap = icecaps_probe(ctx, NULL, NULL);     /* everything, default options */
if (!snap) { fprintf(stderr, "%s\n", icecaps_last_error()); /* "audiocaps: …" names the library */ }

const ac_snapshot  *audio   = icecaps_audio(snap);    /* AudioCaps' own snapshot, as is; NULL if it isn't there */
const dc_snapshot  *display = icecaps_display(snap);
const inc_snapshot *input   = icecaps_input(snap);
size_t n = ac_snapshot_endpoint_count(audio);         /* the libraries' calls, unchanged */

char *links = icecaps_links_json(snap);               /* what the bundle adds */
icecaps_string_free(links);
icecaps_snapshot_free(snap);                          /* frees the three parts too */
icecaps_context_free(ctx);
```

- The parts are borrowed until `icecaps_snapshot_free`; `ac_snapshot_clone` (and the others) keep
  one longer.
- Strings: `char *` is yours (free `icecaps_*` strings with `icecaps_string_free`, a library's with
  that library's `*_string_free`); `const char *` is borrowed.
- Snapshots are immutable; the bundle's generation counts its successful probes, and each part keeps
  its library's own.
- **Check each part for NULL** before you use it. In 1.0 a part is missing only when you left it out, and a library that
  fails fails the whole probe. A later version may return the other parts instead and name the failure in the snapshot.

## Threads

| Calls on | At the same time from several threads? |
| --- | --- |
| one context | No, one thread at a time. It may be another thread each time |
| different contexts | Yes |
| one snapshot, its parts and the libraries' calls on them included | Yes, also while its context probes again. Nothing in it changes |
| freeing a context or a snapshot | Only when no other call is using it. Snapshots outlive their context |

`icecaps_last_error` belongs to the thread: read it on the thread whose call failed. An app that opens X11 connections itself
has one thing more to mind, at the top of this page.

## Scope and options

One object each, with a section per library, passed to that library unchanged:

```json
{ "audio": { "endpoint_classes": ["hardware"] }, "display": null, "input": false }
```

A missing or `null` section means that library's default (everything, or its default options);
`false` leaves the library out of this probe (its part is NULL). `icecaps_probe(ctx, NULL, NULL)`
probes all three with their defaults. Ask only for what you need, as the libraries' guides say:
CEC, DDC/CI and the other opt-ins stay opt-ins.

**CEC runs in one library per probe.** The three libraries share no lock, and two of them querying
one CEC adapter at once could disturb each other. When more than one section sets `"cec": true`,
IceCaps keeps it in the first of InputCaps, AudioCaps, DisplayCaps and sets it to `false` in the
others for that probe. The snapshot's `cec` says what happened:
`{"library": "input", "turned_off": ["audio"]}` (`library` is `null` when no section asked). To have
CEC in AudioCaps (the devices behind a sink, for lip sync), ask for it there only; probe again to
read it in another library.

## The links

`icecaps_links_json` (and the snapshot's `links`) is a list. Every link has `kind`, `confidence`
(`matched`: the same identity read in two libraries; `likely`: inferred from the path; `unknown`:
the data to tell is missing), `members` (`{part, id}`), `evidence` (one sentence per fact) and, for
the questions, `result`.

**Until 2.0 things are only added,** so write your app for it:

- **Build on** `kind`, `confidence`, `result`, each member's `part` and `id`, and in `icecaps_can_play`'s reasons `answer` and
  `display_id`.
- **Skip what you don't know:** fields at any level, kinds of link and parts. Take a `state` or a setup `name` you don't know as
  unknown. The published schema lets all of these in.
- **Don't build on** the order of links and members, or on the wording of `evidence`, reasons and error texts. Those are
  for people.

| Kind | Answers | `result` |
| --- | --- | --- |
| `same_device` | Which display, HDMI audio endpoint and CEC device are one box; which Bluetooth audio endpoints and input devices are one headset | — |
| `av_sync` | The audio delay to start from so sound meets the picture | `{state: known\|estimated\|unknown, audio_delay_ms}` |
| `audio_follows_picture` | Whether sound goes to the screen showing the picture | `{state: to_display\|other_device\|elsewhere\|unknown}` |
| `setup` | Which setup this is | `{name: deck_handheld\|deck_docked\|desk\|living_room\|null}` |

- **`av_sync`:** `audio_delay_ms` is in whole milliseconds, or null. Above zero, delay the sound by it. Below zero, the sound already
  comes later than the picture, and delaying it makes it worse.
  The link's `confidence` says how sure it is which sound output and display belong together; `state` says it about the delay.
- **`same_device`:** an `input` member whose id starts with `cec:` is a CEC adapter (`cec:cec0`) or a CEC device
  (`cec:1.0.0.0`) from InputCaps' `remotes`. It isn't an input device, so `inc_snapshot_device_json` doesn't find it.

Treat each answer as a default the user can change. An `unknown` always says what was missing; a
`likely` setup says which piece of evidence it didn't see. IceCaps reports; applying a delay or
choosing a profile stays your app's job.

```c
char *why = NULL;
int a = icecaps_can_play(snap, "alsa:card1/pcm9p", NULL /* the display linked to it */,
                         "pipe_wire", "{\"codec\":\"eac3\",\"channels\":6}",
                         NULL, "{\"width\":3840,\"height\":2160,\"frame_rate_millihz\":24000}", &why);
/* ICECAPS_YES, ICECAPS_NO (either library said no), ICECAPS_UNKNOWN, ICECAPS_ERROR */
icecaps_string_free(why);   /* {"audio": {...}, "display": {...}, "display_id": "..."} */
```

NULL is enough when the audio output has a linked display. When it has none (analog output, or two
connected displays of one model that nothing tells apart), nobody can tell about the picture. The answer is then
`ICECAPS_NO` if the sound alone can't play, else `ICECAPS_UNKNOWN`, and the reasons say so:

```json
{"audio": {"answer": "yes", "reason": null},
 "display": {"path": null, "answer": "unknown", "missing": "no display is linked to alsa:card0/pcm3p; name one"},
 "display_id": null}
```

`display_id` null is the sign to ask: list the displays with `dc_snapshot_endpoint_id`, let the user choose
among the connected ones, and pass that id; `films()` in each of the four examples does this.

`ICECAPS_ERROR` is only for a wrong call: an id that isn't in the snapshot, an argument that can't be read, or a part you
left out. A part that is missing because its library failed, in a later version, would be `ICECAPS_UNKNOWN`.

## Fixtures

`icecaps_context_new_fixture(dir)` replays `dir/audio`, `dir/display` and `dir/input`, each one
library's fixture (from that library's `capture` and `import` commands); any subset works. Capture
all three at the same moment on the same machine, or the connector names and identities won't line
up (`scripts/capture-scenarios.sh` shows how). A Bluetooth device's audio and buttons don't join in a
replay: captures number the addresses, each on its own, and the link says so. `tests/fixtures/scenarios/` has the lab's living
room, desk and Deck.

## Sandboxes

`packaging/README.md`: the union of the three libraries' permissions, and what the bundle's sandbox
gate showed. Nothing fails for want of a permission; each library names what it can't see and the
fix.

## Not in 1.0

Windows (IceCaps 1.1, after the three libraries' Windows releases), macOS, a bundle-level watch
(use each library's watch on a context of its own meanwhile), and new probing: anything new goes
into one of the three libraries.
