/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* LD_AUDIT=slow.so: each of the four libraries takes 300 ms more to open, as from a slow disk, whoever opens it and
 * whenever. That is longer than a probe's time limit for a whole part (150 ms). */
#define _GNU_SOURCE
#include <link.h>
#include <string.h>
#include <unistd.h>

unsigned la_version(unsigned v) { return v < LAV_CURRENT ? v : LAV_CURRENT; }

unsigned la_objopen(struct link_map *m, Lmid_t id, uintptr_t *cookie) {
    static const char *const slow[] = {"/libpipewire-0.3.so.0", "/libasound.so.2", "/libpulse.so.0", "/libxcb.so.1"};
    (void)id; (void)cookie;
    for (int k = 0; k < 4; k++) {
        const char *at = strstr(m->l_name, slow[k]);
        if (at && !at[strlen(slow[k])]) usleep(300000);
    }
    return 0;
}
