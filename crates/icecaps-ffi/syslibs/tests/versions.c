/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* versions NAME@VERSION...: dlsym, which the stand-ins use, must find the same function as a program linked with the
 * library gets. ALSA has two versions of some. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdio.h>
#include <string.h>
int main(int argc, char **argv) {
    int bad = 0;
    for (int i = 1; i < argc; i++) {
        char *at = strchr(argv[i], '@');
        if (!at) return 2;
        *at = 0;
        void *h = dlopen(!strncmp(argv[i], "snd_", 4) ? "libasound.so.2" : "libpulse.so.0", RTLD_NOW);
        void *a = h ? dlsym(h, argv[i]) : NULL;
        if (!a || a != dlvsym(h, argv[i], at + 1)) { printf("  %s: not the version %s\n", argv[i], at + 1); bad = 1; }
    }
    printf("  %d versioned functions looked up\n", argc - 1);
    return bad;
}
