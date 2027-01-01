/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* alsa-lib alone, no IceCaps: eight threads each write out the shared configuration and open every card's controls,
 * as AudioCaps does from eight contexts. */
#include <alsa/asoundlib.h>
#include <pthread.h>
static pthread_barrier_t start;
static void *one(void *arg) {
    (void)arg;
    pthread_barrier_wait(&start);
    snd_config_t *c; snd_output_t *o; char name[32];
    snd_config_update();
    if (snd_config_update_ref(&c) == 0) { snd_output_buffer_open(&o); snd_config_save(c, o); snd_output_close(o); snd_config_unref(c); }
    for (int card = -1; snd_card_next(&card) == 0 && card >= 0;) {
        snd_hctl_t *h; snprintf(name, sizeof name, "hw:%d", card);
        if (snd_hctl_open(&h, name, SND_CTL_NONBLOCK) == 0) { snd_hctl_load(h); snd_hctl_close(h); }
    }
    return NULL;
}
int main(void) {
    pthread_t t[8]; pthread_barrier_init(&start, NULL, 8);
    for (int k = 0; k < 8; k++) pthread_create(&t[k], NULL, one, NULL);
    for (int k = 0; k < 8; k++) pthread_join(t[k], NULL);
    return 0;
}
