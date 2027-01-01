/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* IceCaps C API: AudioCaps, DisplayCaps and InputCaps in one library (libicecaps.so.1).
 *
 * The three libraries' own headers are included unchanged, so ac_*, dc_* and inc_* code works as
 * with the single libraries; an app moving to IceCaps only changes what it links. The icecaps_*
 * calls add one probe over all three. Conventions are the libraries': char * results are owned
 * (free with icecaps_string_free), const results are borrowed from their handle, NULL plus
 * icecaps_last_error() on failure, NULL ignored by frees. Design: docs/design/P2-bundle.md.
 *
 * Threads. A context: one thread at a time; it needn't be the thread that made it. Different
 * contexts: any threads at the same time. A snapshot never changes, so any number of threads may
 * read it at the same time, its three parts included, whatever its context is doing. Free a context
 * or a snapshot only when no other call is using it. icecaps_last_error() is each thread's own. */

#ifndef ICECAPS_H
#define ICECAPS_H

#include <stdint.h>

#include "audiocaps.h"
#include "displaycaps.h"
#include "inputcaps.h"

/* ABI version of libicecaps.so.1. */
#define ICECAPS_ABI_VERSION 1

/* icecaps_can_play answers (the same values as AudioCaps' AC_YES ... AC_ERROR). ICECAPS_ERROR means
 * a wrong call; what merely can't be told is ICECAPS_UNKNOWN. */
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
 * off in the others (the snapshot's "cec" says so). Free the result with icecaps_snapshot_free.
 * NULL on error, in this version also when a single library fails. A later version may return the
 * other parts then and name the failure in the snapshot, so check each part before using it. */
icecaps_snapshot *icecaps_probe(icecaps_context *ctx, const char *scope_json, const char *options_json);

/* Frees a combined snapshot and the three snapshots it holds. NULL is ignored. */
void icecaps_snapshot_free(icecaps_snapshot *snap);

/* The bundle's generation: 1 for a context's first successful probe (failed probes don't count).
 * Each part keeps its library's own. */
uint64_t icecaps_snapshot_generation(const icecaps_snapshot *snap);

/* The libraries' own snapshots, borrowed until icecaps_snapshot_free (clone to keep one longer).
 * NULL when that part isn't there: the library was left out, or, in a later version, it failed
 * although it was asked for. Check each one. */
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
 * display_id: the display same_device links to audio_id; NULL display_path: the display's preferred
 * one) and joins them: ICECAPS_NO if either says
 * no, ICECAPS_YES if both say yes, else ICECAPS_UNKNOWN.
 *
 * With display_id NULL and no display linked to audio_id (an analog output, or two connected
 * displays of one model), the picture's answer is unknown: the result is ICECAPS_NO if the sound
 * can't play, else ICECAPS_UNKNOWN. Let the user choose a display and pass its id. The picture is
 * unknown too for a display with no usable presentation path, such as an unplugged one.
 *
 * ICECAPS_ERROR is a wrong call: no snapshot, an id that isn't in it, a string that is missing, not
 * UTF-8 or not understood, or a part that was left out of the probe. A part missing because its
 * library failed (see icecaps_probe) would be ICECAPS_UNKNOWN.
 *
 * When reasons_json isn't NULL it receives an owned JSON object (NULL on ICECAPS_ERROR):
 * {"audio": {"answer": "yes"|"no"|"unknown", "reason": text or null}, "display": what
 * dc_snapshot_can_show returns, "display_id": the display asked about}. display_id is null when none
 * was linked; "display" then says so in "missing", and "audio" still holds the sound's answer. */
int icecaps_can_play(const icecaps_snapshot *snap, const char *audio_id, const char *display_id,
                     const char *audio_path, const char *audio_format_json,
                     const char *display_path, const char *content_json, char **reasons_json);

#ifdef __cplusplus
}
#endif

#endif /* ICECAPS_H */
