# IceCaps

IceCaps is the bundle of the three caps libraries — [AudioCaps](https://github.com/Stealthx3/audiocaps),
[DisplayCaps](https://github.com/Stealthx3/displaycaps) and InputCaps — for Linux apps that want all
three: one shared library, one header and one command, plus the answers no single library can give
because they need two of them at once (which display, audio sink and CEC remote are the same TV; the
lip-sync offset to start from; whether sound follows the picture; which setup this is).

**Status:** in development (P0, the shared EDID parity vectors). Not released.

## What's here today

- `parity/` — the shared EDID parity vectors: EDIDs that AudioCaps and DisplayCaps must read
  identically, with expected answers ([parity/README.md](parity/README.md)).
- `crates/icecaps-parity` — runs every vector through both libraries' EDID parsers at their pinned
  releases and reports each difference.
- `tools/parity/` — how the set is built: the source list, the builder and an independent
  reference decoder for the expected answers.

## Coming (see [docs/PLAN.md](docs/PLAN.md))

- `libicecaps.so.1` and `icecaps.h`, carrying the three libraries' C APIs unchanged (`ac_`, `dc_`,
  `inc_`) plus `icecaps_probe` and a combined snapshot.
- The `icecaps` command, printing the combined report.
- Cross-checks: same device, audio-video sync, audio follows the picture, whole setups and
  `icecaps_can_play`.

## Building and testing

Everything builds and runs in a lab VM (VM Lab Standard; see [docs/LAB.md](docs/LAB.md)):

```bash
scripts/lab.sh up
scripts/lab.sh run 'bash scripts/provision.sh'
scripts/lab.sh run 'cargo test -p icecaps-parity && python3 tools/parity/build.py --check'
```

## Licence

LGPL-2.1-or-later ([LICENSE](LICENSE), [NOTICE](NOTICE)), like AudioCaps and DisplayCaps.
InputCaps' code is included under its own terms (MIT OR Apache-2.0).
