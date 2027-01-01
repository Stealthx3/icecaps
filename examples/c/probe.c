/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* Adapted from AudioCaps v1.1.3 examples/c/probe.c (commit e9dfe6d).
 * IceCaps from C: one probe over AudioCaps, DisplayCaps and InputCaps, then each library's own API
 * on its part, and a check that each part is exactly what the library gives on its own.
 * Build: cc -Iinclude examples/c/probe.c -Ltarget/release -licecaps -o probe-c
 * Run:   LD_LIBRARY_PATH=target/release ./probe-c COMBINED_FIXTURE_DIR
 *        (DIR/audio, DIR/display, DIR/input: one library's fixture each) */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "icecaps.h"

static const char *OPTIONS =
    "{\"audio\":{\"deadline_ms\":0},\"display\":{\"deadline_ms\":0},\"input\":{\"deadline_ms\":0}}";
static const char *ONE = "{\"deadline_ms\":0}";
static const char *ANSWER[] = {"error", "unknown", "no", "yes"}; /* index: answer + 2 */

/* Can this film play on an audio output and a display? NULL for the display means the one the
 * bundle links to that output, which is all most setups need. `linked` turns 0 when there is none:
 * analog output, or two connected displays of one model that nothing tells apart. Then list the
 * displays, let the user choose (offer the connected ones), and pass that id. */
static int film(const icecaps_snapshot *snap, const char *audio_id, const char *display_id, int *linked) {
    char *why = NULL;
    int a = icecaps_can_play(snap, audio_id, display_id, "pipe_wire", "{\"codec\":\"ac3\"}", NULL,
                             "{\"width\":3840,\"height\":2160,\"frame_rate_millihz\":23976}", &why);
    /* Your app reads this with its JSON parser. */
    *linked = !why || !strstr(why, "\"display_id\":null");
    icecaps_string_free(why);
    return a;
}

static void films(const icecaps_snapshot *snap) {
    const ac_snapshot *audio = icecaps_audio(snap);
    const dc_snapshot *display = icecaps_display(snap);
    if (!audio || !display) return;
    size_t outputs = ac_snapshot_endpoint_count(audio), linked = 0;
    int has_display;
    for (size_t k = 0; k < outputs; k++) {
        const char *id = ac_snapshot_endpoint_id(audio, k);
        int a = film(snap, id, NULL, &has_display);
        if (!has_display) continue;
        linked++;
        printf("film on %s and its linked display: %s\n", id, ANSWER[a + 2]);
    }
    if (linked || !outputs) return;
    const char *id = ac_snapshot_endpoint_id(audio, 0);
    for (size_t k = 0; k < dc_snapshot_endpoint_count(display); k++) {
        const char *chosen = dc_snapshot_endpoint_id(display, k);
        printf("film on %s and %s: %s\n", id, chosen, ANSWER[film(snap, id, chosen, &has_display) + 2]);
    }
}

static char *path(const char *dir, const char *part) {
    size_t n = strlen(dir) + strlen(part) + 2;
    char *p = malloc(n);
    snprintf(p, n, "%s/%s", dir, part);
    return p;
}

/* Each part must equal the library's own probe of the same fixture, byte for byte. */
static void same_as_direct(const char *dir, const icecaps_snapshot *snap) {
    char *p = path(dir, "audio");
    ac_context *a = ac_context_new_fixture(p);
    if (a && icecaps_audio(snap)) {
        ac_snapshot *s = ac_probe(a, NULL, ONE);
        char *x = ac_snapshot_json(s), *y = ac_snapshot_json(icecaps_audio(snap));
        printf("audio pass-through %s\n", strcmp(x, y) == 0 ? "identical" : "DIFFERENT");
        ac_string_free(x); ac_string_free(y); ac_snapshot_free(s);
    }
    ac_context_free(a); free(p);
    p = path(dir, "display");
    dc_context *d = dc_context_new_fixture(p);
    if (d && icecaps_display(snap)) {
        dc_snapshot *s = dc_probe(d, NULL, ONE);
        char *x = dc_snapshot_json(s), *y = dc_snapshot_json(icecaps_display(snap));
        printf("display pass-through %s\n", strcmp(x, y) == 0 ? "identical" : "DIFFERENT");
        dc_string_free(x); dc_string_free(y); dc_snapshot_free(s);
    }
    dc_context_free(d); free(p);
    p = path(dir, "input");
    inc_context *i = inc_context_new_fixture(p);
    if (i && icecaps_input(snap)) {
        inc_snapshot *s = inc_probe(i, NULL, ONE);
        char *x = inc_snapshot_json(s), *y = inc_snapshot_json(icecaps_input(snap));
        printf("input pass-through %s\n", strcmp(x, y) == 0 ? "identical" : "DIFFERENT");
        inc_string_free(x); inc_string_free(y); inc_snapshot_free(s);
    }
    inc_context_free(i); free(p);
}

int main(int argc, char **argv) {
    printf("icecaps %s abi %u schema %s\n", icecaps_version(), icecaps_abi_version(),
           icecaps_schema_version());
    printf("audiocaps abi %u schema %s\n", ac_abi_version(), ac_schema_version());
    printf("displaycaps abi %u schema %s\n", dc_abi_version(), dc_schema_version());
    printf("inputcaps abi %u schema %s\n", inc_abi_version(), inc_schema_version());
    if (argc < 2) {
        fprintf(stderr, "usage: probe-c COMBINED_FIXTURE_DIR\n");
        return 2;
    }
    icecaps_context *ctx = icecaps_context_new_fixture(argv[1]);
    if (!ctx) {
        fprintf(stderr, "context: %s\n", icecaps_last_error());
        return 1;
    }
    icecaps_snapshot *snap = icecaps_probe(ctx, NULL, OPTIONS);
    if (!snap) {
        fprintf(stderr, "probe: %s\n", icecaps_last_error());
        return 1;
    }
    printf("generation %llu\n", (unsigned long long)icecaps_snapshot_generation(snap));
    const ac_snapshot *audio = icecaps_audio(snap);
    if (audio) {
        size_t n = ac_snapshot_endpoint_count(audio);
        printf("audio generation %llu endpoints %zu\n", (unsigned long long)ac_snapshot_generation(audio), n);
        for (size_t k = 0; k < n; k++) {
            const char *id = ac_snapshot_endpoint_id(audio, k);
            char *reason = NULL;
            int a = ac_can_play(audio, id, "pipe_wire", "{\"codec\":\"ac3\"}", &reason);
            printf("  %s ac3 %s\n", id, ANSWER[a + 2]);
            ac_string_free(reason);
        }
    }
    const dc_snapshot *display = icecaps_display(snap);
    if (display) {
        size_t n = dc_snapshot_endpoint_count(display);
        printf("display generation %llu endpoints %zu\n", (unsigned long long)dc_snapshot_generation(display), n);
        for (size_t k = 0; k < n; k++) printf("  %s\n", dc_snapshot_endpoint_id(display, k));
    }
    const inc_snapshot *input = icecaps_input(snap);
    if (input) {
        size_t n = inc_snapshot_device_count(input);
        printf("input generation %llu devices %zu\n", (unsigned long long)inc_snapshot_generation(input), n);
        for (size_t k = 0; k < n; k++) printf("  %s\n", inc_snapshot_device_id(input, k));
    }
    films(snap);
    char *links = icecaps_links_json(snap);
    printf("links %s\n", links);
    icecaps_string_free(links);
    char *all = icecaps_snapshot_json(snap);
    printf("combined_bytes %zu\n", strlen(all));
    icecaps_string_free(all);
    same_as_direct(argv[1], snap);
    icecaps_snapshot_free(snap);
    icecaps_context_free(ctx);
    return 0;
}
