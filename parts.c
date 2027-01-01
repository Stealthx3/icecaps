/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* parts LETTERS: the process' first probes at once, from eight contexts of every part named: a sound, d display, i input. */
#include <pthread.h>
#include <string.h>
#include "icecaps.h"
#define NO_LIMIT "{\"deadline_ms\":0}"
static pthread_barrier_t start;
static void *a(void *x) { ac_context *c = ac_context_new(); pthread_barrier_wait(&start); ac_snapshot_free(ac_probe(c, NULL, NO_LIMIT)); ac_context_free(c); return x; }
static void *d(void *x) { dc_context *c = dc_context_new(); pthread_barrier_wait(&start); dc_snapshot_free(dc_probe(c, NULL, NO_LIMIT)); dc_context_free(c); return x; }
static void *i(void *x) { inc_context *c = inc_context_new(); pthread_barrier_wait(&start); inc_snapshot_free(inc_probe(c, NULL, NO_LIMIT)); inc_context_free(c); return x; }
int main(int argc, char **argv) {
    pthread_t t[24];
    int n = 0, parts = argc == 2 ? (int)strlen(argv[1]) : 0;
    if (parts < 1 || parts > 3) return 2;
    pthread_barrier_init(&start, NULL, 8 * (unsigned)parts);
    for (int p = 0; p < parts; p++)
        for (int k = 0; k < 8; k++) pthread_create(&t[n++], NULL, argv[1][p] == 'a' ? a : argv[1][p] == 'd' ? d : i, NULL);
    while (n) pthread_join(t[--n], NULL);
    return 0;
}
