/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* load FILE: does the library load? load FILE OUT: one IceCaps probe through it, its JSON into OUT. */
#include <dlfcn.h>
#include <stdio.h>
int main(int c, char **v) {
    void *h = dlopen(v[1], RTLD_NOW);
    if (!h) { printf("does not load: %s\n", dlerror()); return 1; }
    if (c < 3) { puts("loads"); return 0; }
    void *(*ctx)(void) = (void *(*)(void))dlsym(h, "icecaps_context_new");
    void *(*probe)(void *, const char *, const char *) =
        (void *(*)(void *, const char *, const char *))dlsym(h, "icecaps_probe");
    char *(*json)(void *) = (char *(*)(void *))dlsym(h, "icecaps_snapshot_json");
    void *s = probe(ctx(), NULL, NULL);
    char *j = s ? json(s) : NULL;
    if (!j) { puts("no snapshot"); return 2; }
    FILE *f = fopen(v[2], "w");
    fputs(j, f); fclose(f);
    puts("answers");
    return 0;
}
