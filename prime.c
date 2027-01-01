/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* A possible cure, preloaded: libXau fills its static path buffer once, before any thread. Later calls keep the buffer. */
#include <dlfcn.h>
__attribute__((constructor)) static void prime(void) {
    void *x = dlopen("libxcb.so.1", RTLD_NOW | RTLD_LOCAL | RTLD_NODELETE);
    char *(*name)(void) = x ? (char *(*)(void))dlsym(x, "XauFileName") : 0;
    if (name) name();
}
