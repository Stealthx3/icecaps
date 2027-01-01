# IceCaps

IceCaps is the bundle of the three caps libraries — [AudioCaps](https://github.com/Stealthx3/audiocaps),
[DisplayCaps](https://github.com/Stealthx3/displaycaps) and [InputCaps](https://github.com/Stealthx3/inputcaps) — for Linux apps that want all
three: one shared library, one header and one command, plus the answers no single library can give
because they need two of them at once (which display, audio sink and CEC remote are the same TV; the
lip-sync offset to start from; whether sound follows the picture; which setup this is).

**Status:** 1.0.0 for Linux ([release notes](docs/release-notes/v1.0.0.md)).

Using it: [docs/consumers.md](docs/consumers.md); moving an app from the three libraries:
[docs/migrating.md](docs/migrating.md). Packaging: [packaging/README.md](packaging/README.md).

## What's here today

- `libicecaps.so.1` (`crates/icecaps-ffi`) and `include/icecaps.h`: the three libraries' C APIs
  (`ac_`, `dc_`, `inc_`), unchanged, plus `icecaps_probe`, which probes all three with one scope
  and returns a combined snapshot (`schema/icecaps-snapshot-v1.schema.json`). An app written
  against one library moves to IceCaps by changing only what it links.
- The `icecaps` command (`crates/icecaps-cli`): `icecaps probe`, `icecaps replay DIR`,
  `icecaps --version`.
- The cross-checks, in the combined snapshot's `links` (`crates/icecaps-rules`): which display,
  HDMI audio sink and CEC device are the same box; the lip-sync delay to start from (known,
  estimated or unknown); whether sound follows the picture; which setup this is (Deck handheld or
  docked, desk, living room). `icecaps_can_play` answers for a film's picture and sound together.
- Examples in C, C++, Python and .NET (`examples/`).
- `parity/`: the shared EDID parity vectors that AudioCaps and DisplayCaps must read identically,
  with expected answers ([parity/README.md](parity/README.md)), and the runner
  (`crates/icecaps-parity`).

```c
icecaps_context  *ctx  = icecaps_context_new();
icecaps_snapshot *snap = icecaps_probe(ctx, NULL, NULL);
const ac_snapshot *audio = icecaps_audio(snap);      /* AudioCaps' own snapshot, as is */
size_t n = ac_snapshot_endpoint_count(audio);
icecaps_snapshot_free(snap);
icecaps_context_free(ctx);
```

## Needed at run time

For full answers: `libpipewire-0.3.so.0`, `libpulse.so.0`, `libasound.so.2` and `libxcb.so.1`. IceCaps opens them when it
needs them and also loads without them; then the part that needs the missing one is `unknown`. Packages must name them
as dependencies themselves, because the binary no longer does
([docs/consumers.md](docs/consumers.md#libraries-icecaps-needs-at-run-time)).

## Coming (see [docs/PLAN.md](docs/PLAN.md))

- IceCaps for Windows (1.1).

## Building and testing

Everything builds and runs in a lab VM (VM Lab Standard; see [docs/LAB.md](docs/LAB.md)):

```bash
scripts/lab.sh up
scripts/lab.sh run 'bash scripts/provision.sh'
scripts/lab.sh run 'cargo test && bash scripts/gate-examples.sh'
```

## Licence

LGPL-2.1-or-later ([LICENSE](LICENSE), [NOTICE](NOTICE)), like the three libraries it links.
