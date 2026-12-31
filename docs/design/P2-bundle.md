# P2 design: the bundle

The IceCaps plan's P2: *the IceCaps crate linking the three libraries; `icecaps.h`; `icecaps_probe`
and the combined snapshot and schema; the `icecaps` CLI.* Gate: *the C, C++, Python and .NET
examples call all three APIs through IceCaps and print the same output as the single libraries on
the same fixtures.*

The libraries' refinement pass (R1, Wed 30 Dec) may still change their internals, and the bundle is
reviewed with them before feature additions. So the one rule of this design is **thin seams**:
IceCaps touches the libraries only through what they already promise apps.

## 1. The seam: the libraries' C ABI v1, nothing else

- IceCaps links `audiocaps-ffi` (v1.1.3), `displaycaps-ffi` (v1.0.0) and `inputcaps-ffi` (v1.0.0)
  as rlibs into one cdylib, `libicecaps.so.1` (soname set by IceCaps' build script; the libraries'
  own soname arguments apply only to their own cdylibs).
- rustc exports every `#[no_mangle] extern "C"` function of every linked crate from a cdylib and
  nothing else, so the three APIs come out unchanged: `ac_*`, `dc_*`, `inc_*`, plus `icecaps_*`.
  A symbol check enforces exactly these four prefixes.
- IceCaps' own code calls the libraries **only through their exported C functions** (`ac_probe`,
  `ac_snapshot_json`, …), never their Rust model or backend crates. What R1 changes inside a library
  cannot break IceCaps unless it changes the C ABI, which is versioned (`*_ABI_VERSION`).
- The three headers are shipped unchanged next to `icecaps.h`, copied verbatim from the pinned tags
  (`scripts/vendor-deps.sh --check` keeps them equal).

## 2. The API (`include/icecaps.h`, prefix `icecaps_`, ABI version 1)

```c
#include "audiocaps.h"
#include "displaycaps.h"
#include "inputcaps.h"

#define ICECAPS_ABI_VERSION 1
typedef struct icecaps_context icecaps_context;
typedef struct icecaps_snapshot icecaps_snapshot;

uint32_t icecaps_abi_version(void);
const char *icecaps_version(void);           /* "0.1.0" */
const char *icecaps_schema_version(void);    /* "icecaps-snapshot-v1" */
const char *icecaps_last_error(void);
void icecaps_string_free(char *s);

icecaps_context *icecaps_context_new(void);
icecaps_context *icecaps_context_new_fixture(const char *dir);
void icecaps_context_free(icecaps_context *ctx);

icecaps_snapshot *icecaps_probe(icecaps_context *ctx, const char *scope_json, const char *options_json);
void icecaps_snapshot_free(icecaps_snapshot *snap);
uint64_t icecaps_snapshot_generation(const icecaps_snapshot *snap);
const ac_snapshot  *icecaps_audio(const icecaps_snapshot *snap);
const dc_snapshot  *icecaps_display(const icecaps_snapshot *snap);
const inc_snapshot *icecaps_input(const icecaps_snapshot *snap);
char *icecaps_links_json(const icecaps_snapshot *snap);
char *icecaps_snapshot_json(const icecaps_snapshot *snap);
```

The plan's sketch (`icecaps_context_new`, `icecaps_probe`, `icecaps_audio`, `icecaps_display`,
`icecaps_links_json`, `icecaps_context_new_fixture`) plus only what any handle API needs: versions,
errors, frees, the generation, the input part (the sketch shows two of three) and the combined JSON
the CLI prints. No watch, no clone, no cross-check calls: watches stay per library for now, and the
cross-checks (`icecaps_can_play` and the links' content) are P3.

Conventions are the libraries': `char *` results are owned (free with `icecaps_string_free`),
`const` results are borrowed; NULL plus `icecaps_last_error()` on failure; NULL arguments to frees
are ignored.

- **Contexts.** `icecaps_context_new` makes one context per library on the live system and fails if
  any fails. `icecaps_context_new_fixture(dir)` replays a combined fixture: `dir/audio`,
  `dir/display` and `dir/input`, each one library's fixture. A missing subdirectory leaves that
  library out of the bundle's snapshots (its part is NULL and `null` in the JSON), so a
  single-library fixture runs through IceCaps unchanged; a fixture context never falls back to the
  live system. At least one part must exist.
- **One probe.** `icecaps_probe` passes each library its own section of one scope and one options
  object, unchanged: `{"audio": …, "display": …, "input": …}`. A missing or `null` section means
  that library's default (everything, default options), `false` leaves the library out of this
  probe. NULL scope or options means `{}`. The three probes run one after another (a seam: running
  them in parallel is a later, internal change). The bundle's own generation counts its successful probes;
  each part keeps its library's generation.
- **CEC in one library per probe** (refinement C-22, 31 Dec). The libraries share no lock, so
  when several options sections set `"cec": true`, IceCaps keeps it in the first of InputCaps,
  AudioCaps, DisplayCaps (InputCaps finds adapters through the system root, so it works from a
  fixture, and its adapters feed the same-device check), sets it to `false` in the others, and
  reports both in the combined snapshot's `cec` object. This is the one place IceCaps edits a
  section before passing it on.
- **Errors.** A library that fails its probe fails `icecaps_probe`, and `icecaps_last_error()`
  reads `audiocaps: <that library's last error>` (or `displaycaps:`, `inputcaps:`). The libraries
  report missing data as unknown values, not errors, so failures mean bad input.
- **Parts.** `icecaps_audio` etc. return the library's own snapshot handle, borrowed from the
  bundle snapshot (valid until `icecaps_snapshot_free`; `ac_snapshot_clone` keeps one longer).
  Existing `ac_*`, `dc_*` and `inc_*` code reads it unchanged.

## 3. The combined snapshot (`icecaps-snapshot-v1`)

```json
{
  "schema": "icecaps-snapshot-v1",
  "icecaps": "0.1.0",
  "generation": 1,
  "libraries": {
    "audiocaps":   { "version": "1.1.3", "abi": 1, "schema": "<ac_schema_version()>" },
    "displaycaps": { "version": "1.0.0", "abi": 1, "schema": "<dc_schema_version()>" },
    "inputcaps":   { "version": "1.0.0", "abi": 1, "schema": "<inc_schema_version()>" }
  },
  "audio":   <ac_snapshot_json(), byte for byte, or null>,
  "display": <dc_snapshot_json(), byte for byte, or null>,
  "input":   <inc_snapshot_json(), byte for byte, or null>,
  "links": []
}
```

- The parts are the libraries' own JSON, embedded as the exact bytes each library produced, not
  re-serialized: that is what makes the pass-through test byte-exact, and it keeps IceCaps from
  depending on the libraries' schemas.
- `links` is P3's: each link will name its kind, its members, its evidence and how sure it is
  (`matched`, `likely`, `unknown`). In P2 it is always empty; the schema fixes only that envelope
  (`schema/icecaps-snapshot-v1.schema.json`), so P3 fills it without a schema change.
- Library versions are build-time constants checked against `Cargo.lock` by a test, so a release
  names exactly what it carries.

## 4. The CLI (`icecaps`)

`icecaps probe [--scope JSON] [--options JSON]` and `icecaps replay DIR` print the combined
snapshot as `icecaps_snapshot_json` gives it; `icecaps --version` prints IceCaps' version and the
three libraries'. It calls IceCaps' own C ABI, as an app would.

## 5. Dependencies

AudioCaps and DisplayCaps come from their public repositories at their tags (Cargo git
dependencies; `Cargo.lock` pins the commits). InputCaps has no public repository yet (sitting queue
row 41), so `scripts/vendor-deps.sh` exports tag v1.0.0 of the local checkout with `git archive`
(checking the tag's commit) into `build/deps/inputcaps-v1.0.0`, which the workspace excludes; the
lab receives it with `lab put`. When `Stealthx3/inputcaps` exists, the path dependency becomes a git
dependency at the tag, and nothing else changes.

## 6. Tests and the gate

- **Pass-through (Rust test).** For every fixture of every library (from the pinned checkouts),
  probing through IceCaps gives byte-identical JSON to probing the library directly.
- **Combined JSON.** Valid against the schema; parts embedded verbatim; `links` empty; a missing part
  is `null`; `false` in the scope leaves a library out; errors carry the library's name.
- **Symbol check.** `nm -D` shows only `ac_`, `dc_`, `inc_` and `icecaps_` symbols; soname
  `libicecaps.so.1`; `icecaps.h` compiles as C99 and C++11 on its own.
- **Examples (`scripts/gate-examples.sh`).** (a) Each library's own C, C++, Python and .NET examples,
  unchanged from its pinned tag, linked once against the single library and once against
  `libicecaps`, print byte-identical output on that library's example fixtures. (b) IceCaps' own
  example in the four languages (from AudioCaps' set) calls all three APIs and the `icecaps_` calls
  on combined fixtures and prints identical output in every language, including that each part
  equals the library's direct probe.
- The usual gates: fmt, clippy, cargo-deny, SPDX headers, PII scan; valgrind on the C example.

## 7. Seams left for the refinement pass

- Parallel probes inside `icecaps_probe`.
- A bundle watch (`icecaps_watch_*`) once the libraries' watch APIs are standardized.
- Whether the libraries expose their version at run time (today IceCaps records them at build time).
- The links envelope's fields, before P3 fills them.
