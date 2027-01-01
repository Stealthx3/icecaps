/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* own-x P: four threads of the app connect to X11 themselves, P (0 or 1) display probe at the same moment. */
#include <pthread.h>
#include <stdlib.h>
#include <xcb/xcb.h>
#include "icecaps.h"
static pthread_barrier_t start;
static void *own(void *x) { pthread_barrier_wait(&start); xcb_disconnect(xcb_connect(NULL, NULL)); return x; }
static void *probe(void *x) { dc_context *c = dc_context_new(); pthread_barrier_wait(&start); dc_snapshot_free(dc_probe(c, NULL, "{\"deadline_ms\":0}")); dc_context_free(c); return x; }
int main(int argc, char **argv) {
    int p = argc > 1 && atoi(argv[1]), n = p ? 2 : 4; pthread_t t[5]; /* one own connection against one probe, or four own ones */
    pthread_barrier_init(&start, NULL, (unsigned)n);
    for (int k = 0; k < n; k++) pthread_create(&t[k], NULL, p && !k ? probe : own, NULL);
    for (int k = 0; k < n; k++) pthread_join(t[k], NULL);
    return 0;
}
