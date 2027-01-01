/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* Uses IceCaps alone, and links nothing else.
 * live load                the library loads
 * live probe OUT [N]       N probes (1) without deadlines, the last one's JSON into OUT
 * live first OUT           the process' first probe with the default options, its JSON into OUT
 * live plugin FILE         opens FILE with dlopen
 * live threads NEEDLE...   the process' first probes, from eight threads at once; each must contain every NEEDLE
 * live descriptors NEEDLE...   50 probes after the first two; each must contain every NEEDLE, and no more descriptors may be
 *                          open afterwards
 * live watch NEEDLE        watches sound and displays; runs the command in $CHANGE after the first update and waits for
 *                          one whose snapshot contains NEEDLE ("" waits for the first update only) */
#include <dirent.h>
#include <dlfcn.h>
#include <poll.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include "icecaps.h"

static const char *ALL = "{\"audio\":{\"deadline_ms\":0},\"display\":{\"deadline_ms\":0},\"input\":{\"deadline_ms\":0}}";
static const char *needle;
static char **needles; /* up to a NULL */
static pthread_barrier_t start;
static int updates, found;

static long has_all(const char *j) {
    for (char **n = needles; *n; n++)
        if (!j || !strstr(j, *n)) {
            const char *x = j ? strstr(j, "X display ") : NULL;
            fprintf(stderr, "an answer lacks '%s' (%.70s)\n", *n, x ? x : "nothing about the X server");
            return 0;
        }
    return j != NULL;
}

static int descriptors(void) {
    int n = 0;
    DIR *d = opendir("/proc/self/fd");
    while (d && readdir(d)) n++;
    if (d) closedir(d);
    return n;
}

static void *probe(void *arg) {
    (void)arg;
    icecaps_context *ctx = icecaps_context_new();
    pthread_barrier_wait(&start);
    icecaps_snapshot *s = icecaps_probe(ctx, NULL, ALL);
    char *j = s ? icecaps_snapshot_json(s) : NULL;
    long ok = has_all(j);
    icecaps_string_free(j);
    icecaps_snapshot_free(s);
    icecaps_context_free(ctx);
    return (void *)ok;
}

static void update(void *user, const ac_snapshot *s, const char *diff) {
    (void)user; (void)diff;
    updates++;
    char *j = ac_snapshot_json(s);
    if (j && strstr(j, needle)) found = 1;
    ac_string_free(j);
}
static void display_update(void *user, const dc_snapshot *s, const char *diff) { (void)user; (void)s; (void)diff; }

int main(int argc, char **argv) {
    if (argc < 2) return 2;
    if (!strcmp(argv[1], "load")) return icecaps_abi_version() != 1;
    if (argc < 3) return 2;
    needle = argv[2];
    needles = argv + 2;
    if (!strcmp(argv[1], "plugin")) return !dlopen(argv[2], RTLD_NOW);
    if (!strcmp(argv[1], "probe") || !strcmp(argv[1], "first")) {
        const char *options = strcmp(argv[1], "first") ? ALL : NULL;
        int n = argc > 3 ? atoi(argv[3]) : 1;
        icecaps_context *ctx = icecaps_context_new();
        for (int i = 0; i < n; i++) {
            icecaps_snapshot *s = icecaps_probe(ctx, NULL, options);
            if (!s) { fprintf(stderr, "probe: %s\n", icecaps_last_error()); return 3; }
            if (i == n - 1) {
                char *j = icecaps_snapshot_json(s);
                FILE *f = fopen(argv[2], "w");
                if (!j || !f || fputs(j, f) < 0 || fclose(f)) return 4;
                icecaps_string_free(j);
            }
            icecaps_snapshot_free(s);
        }
        icecaps_context_free(ctx);
        return 0;
    }
    if (!strcmp(argv[1], "threads")) {
        pthread_t t[8];
        long good = 0;
        pthread_barrier_init(&start, NULL, 8);
        for (int k = 0; k < 8; k++) pthread_create(&t[k], NULL, probe, NULL);
        for (int k = 0; k < 8; k++) { void *r; pthread_join(t[k], &r); good += (long)r; }
        return good != 8;
    }
    if (!strcmp(argv[1], "descriptors")) {
        icecaps_context *ctx = icecaps_context_new();
        int before = 0, after = 0;
        for (int i = 0; i < 52; i++) {
            if (i == 2) before = descriptors();
            icecaps_snapshot *s = icecaps_probe(ctx, NULL, ALL);
            char *j = s ? icecaps_snapshot_json(s) : NULL;
            if (!has_all(j)) return 3;
            icecaps_string_free(j);
            icecaps_snapshot_free(s);
        }
        icecaps_context_free(ctx);
        /* A thread of AudioCaps may still be closing its own. */
        for (int k = 0; k < 20 && (after = descriptors()) > before; k++) usleep(100000);
        printf("%d open descriptors, after 50 probes %d\n", before, after);
        return after > before;
    }
    if (!strcmp(argv[1], "watch")) {
        ac_context *a = ac_context_new();
        dc_context *d = dc_context_new();
        ac_watch *w = ac_watch_new(a, NULL, NULL, AC_WATCH_DISPATCH, update, NULL);
        dc_watch *v = dc_watch_new(d, NULL, NULL, DC_WATCH_DISPATCH, display_update, NULL);
        if (!w || !v) { puts("no watch"); return 3; }
        int asked = 0;
        for (int k = 0; k < 300 && !(updates && (found || !*needle)); k++) {
            struct pollfd p[2] = {{ac_watch_fd(w), POLLIN, 0}, {dc_watch_fd(v), POLLIN, 0}};
            poll(p, 2, 100);
            ac_watch_dispatch(w);
            dc_watch_dispatch(v);
            if (updates && !asked && *needle && getenv("CHANGE")) { asked = 1; if (found || system(getenv("CHANGE"))) return 5; }
        }
        ac_watch_free(w);
        dc_watch_free(v);
        ac_context_free(a);
        dc_context_free(d);
        printf("  %d updates\n", updates);
        return !(updates && (found || !*needle));
    }
    return 2;
}
