/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* IceCaps C API: AudioCaps, DisplayCaps and InputCaps in one library (libicecaps.so.1).
 *
 * The three libraries' own headers are included unchanged, so ac_*, dc_* and inc_* code works as
 * with the single libraries; an app moving to IceCaps only changes what it links. The icecaps_*
 * calls add one probe over all three. Conventions are the libraries': char * results are owned
 * (free with icecaps_string_free), const results are borrowed from their handle, NULL plus
 * icecaps_last_error() on failure, NULL ignored by frees. Design: docs/design/P2-bundle.md. */

#ifndef ICECAPS_H
#define ICECAPS_H

#include <stdint.h>

#include "audiocaps.h"
#include "displaycaps.h"
#include "inputcaps.h"

/* ABI version of libicecaps.so.1. */
#define ICECAPS_ABI_VERSION 1

typedef struct icecaps_context icecaps_context;
typedef struct icecaps_snapshot icecaps_snapshot;

#ifdef __cplusplus
extern "C" {
#endif

/* The ABI version of the loaded library (ICECAPS_ABI_VERSION). */
uint32_t icecaps_abi_version(void);

/* IceCaps' version, e.g. "0.1.0" (static string). */
const char *icecaps_version(void);

/* The combined snapshot's schema id, "icecaps-snapshot-v1" (static string). */
const char *icecaps_schema_version(void);

/* The last icecaps_* error on this thread (empty if none); a library's failure reads
 * "<library>: <its message>". Valid until the next failing call on the thread. */
const char *icecaps_last_error(void);

/* Frees a string returned by an icecaps_* call. NULL is ignored. */
void icecaps_string_free(char *s);

/* A context for the running system: one per library. NULL on error. */
icecaps_context *icecaps_context_new(void);

/* A context replaying a combined fixture: dir/audio, dir/display and dir/input, each one library's
 * fixture. A missing subdirectory leaves that library out; at least one must exist. NULL on error. */
icecaps_context *icecaps_context_new_fixture(const char *dir);

/* Frees a context. Snapshots taken from it stay valid. NULL is ignored. */
void icecaps_context_free(icecaps_context *ctx);

/* Probes every library with its section of scope_json and options_json:
 * {"audio": ..., "display": ..., "input": ...}. A missing or null section means that library's
 * default, false leaves it out; NULL means {}. Free the result with icecaps_snapshot_free. */
icecaps_snapshot *icecaps_probe(icecaps_context *ctx, const char *scope_json, const char *options_json);

/* Frees a combined snapshot and the three snapshots it holds. NULL is ignored. */
void icecaps_snapshot_free(icecaps_snapshot *snap);

/* The bundle's generation: 1 for a context's first successful probe (failed probes don't count).
 * Each part keeps its library's own. */
uint64_t icecaps_snapshot_generation(const icecaps_snapshot *snap);

/* The libraries' own snapshots, borrowed until icecaps_snapshot_free (clone to keep one longer);
 * NULL when that library was left out. */
const ac_snapshot *icecaps_audio(const icecaps_snapshot *snap);
const dc_snapshot *icecaps_display(const icecaps_snapshot *snap);
const inc_snapshot *icecaps_input(const icecaps_snapshot *snap);

/* The links between the three views (owned JSON array); empty until the cross-checks. */
char *icecaps_links_json(const icecaps_snapshot *snap);

/* The combined snapshot (owned JSON, schema icecaps-snapshot-v1); the parts are the libraries'
 * own JSON, byte for byte. */
char *icecaps_snapshot_json(const icecaps_snapshot *snap);

#ifdef __cplusplus
}
#endif

#endif /* ICECAPS_H */
