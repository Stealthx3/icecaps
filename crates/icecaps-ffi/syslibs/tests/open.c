/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* open FILE: opens it with dlopen, as an app that isn't linked with IceCaps does. It must open, and leave no error for an
 * app that asks dlerror() instead of looking at the handle. */
#include <dlfcn.h>
#include <stdio.h>

int main(int argc, char **argv) {
    if (argc != 2) return 2;
    dlerror();
    void *h = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    const char *left = dlerror();
    if (!h || left) printf("  %s, dlerror: %s\n", h ? "opened" : "didn't open", left ? left : "none");
    return !h || left;
}
