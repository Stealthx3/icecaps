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

/* icecaps_can_play answers (the same values as AudioCaps' AC_YES ... AC_ERROR). */
#define ICECAPS_YES 1
#define ICECAPS_NO 0
#define ICECAPS_UNKNOWN -1
#define ICECAPS_ERROR -2

typedef struct icecaps_context icecaps_context;
typedef struct icecaps_snapshot icecaps_snapshot;

#ifdef __cplusplus
extern "C" {
#endif

/* The ABI version of the loaded library (ICECAPS_ABI_VERSION). */
uint32_t icecaps_abi_version(void);

/* IceCaps' version, e.g. "1.0.0", or "1.0.0-preview.3.g2f6ab5d" from a preview build (static string). */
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
 * default, false leaves it out; NULL means {}. CEC runs in at most one library per probe: when
 * several sections set "cec": true, IceCaps keeps the first of input, audio, display and turns it
 * off in the others (the snapshot's "cec" says so). Free the result with icecaps_snapshot_free. */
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

/* The links between the three views (owned JSON array): same_device, av_sync,
 * audio_follows_picture and setup, each with kind, confidence (matched, likely, unknown), members,
 * evidence and, for the questions, result. */
char *icecaps_links_json(const icecaps_snapshot *snap);

/* The combined snapshot (owned JSON, schema icecaps-snapshot-v1); the parts are the libraries'
 * own JSON, byte for byte. */
char *icecaps_snapshot_json(const icecaps_snapshot *snap);

/* Can this film's picture and sound play here together? Asks ac_can_play (audio_id, audio_path,
 * audio_format_json) and dc_snapshot_can_show (display_id, display_path, content_json; NULL
 * display_id: the display same_device links to audio_id) and joins them: ICECAPS_NO if either says
 * no, ICECAPS_YES if both say yes, else ICECAPS_UNKNOWN; ICECAPS_ERROR on a bad argument. When
 * reasons_json isn't NULL it receives an owned JSON object with both libraries' answers. */
int icecaps_can_play(const icecaps_snapshot *snap, const char *audio_id, const char *display_id,
                     const char *audio_path, const char *audio_format_json,
                     const char *display_path, const char *content_json, char **reasons_json);

#ifdef __cplusplus
}
#endif

#endif /* ICECAPS_H */
