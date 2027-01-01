/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* alsa-lib's shared configuration tree from several threads. Needs no sound card: alsa-race.sh makes a configuration
 * (ALSA_CONFIG_PATH) with many definitions, each with a "load" hook that waits for its first lookup.
 * alsa-race openers N   eight threads look up the same N definitions, as snd_ctl_open or snd_pcm_open does
 * alsa-race save N      one thread looks them up, four write the tree out with snd_config_save
 * With -DPROBE, linked with IceCaps or AudioCaps instead of the writers:
 * alsa-race app N       the app's own thread looks them up, one context probes at the same time */
#include <alsa/asoundlib.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef PROBE
#include "audiocaps.h"
#endif
static pthread_barrier_t start;
static int n, done;

static void *look_up(void *arg) {
    snd_config_t *top, *def;
    char name[32];
    pthread_barrier_wait(&start);
    if (snd_config_update_ref(&top) < 0) return arg;
    for (int i = 0; i < n; i++) {
        snprintf(name, sizeof name, "g%04d.x", i);
        if (snd_config_search_definition(top, "ctl", name, &def) >= 0) snd_config_delete(def);
    }
    snd_config_unref(top);
    __atomic_store_n(&done, 1, __ATOMIC_RELEASE);
    return NULL;
}
static void *save(void *arg) {
    pthread_barrier_wait(&start);
    do {
        snd_config_t *top;
        snd_output_t *o;
        if (snd_config_update_ref(&top) < 0) return arg;
        snd_output_buffer_open(&o);
        snd_config_save(top, o);
        snd_output_close(o);
        snd_config_unref(top);
    } while (!__atomic_load_n(&done, __ATOMIC_ACQUIRE));
    return NULL;
}
#ifdef PROBE
static void *probe(void *arg) {
    (void)arg;
    ac_context *c = ac_context_new();
    pthread_barrier_wait(&start);
    ac_snapshot_free(ac_probe(c, NULL, "{\"deadline_ms\":0}"));
    ac_context_free(c);
    return NULL;
}
#else
#define probe save
#endif
int main(int argc, char **argv) {
    if (argc != 3) return 2;
    n = atoi(argv[2]);
    int openers = !strcmp(argv[1], "openers") ? 8 : 1, others = !strcmp(argv[1], "openers") ? 0 : !strcmp(argv[1], "app") ? 1 : 4;
    pthread_t t[8];
    snd_config_update(); /* the tree is there, its hooks are still waiting */
    pthread_barrier_init(&start, NULL, openers + others);
    for (int k = 0; k < openers + others; k++) pthread_create(&t[k], NULL, k < openers ? look_up : !strcmp(argv[1], "app") ? probe : save, NULL);
    for (int k = 0; k < openers + others; k++) pthread_join(t[k], NULL);
    return 0;
}
