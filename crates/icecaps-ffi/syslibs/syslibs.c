/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* IceCaps isn't linked with libpipewire, libasound, libpulse and libxcb: on a system without one of them it
 * wouldn't load at all. scripts/link-gcc.sh links these stand-ins instead (stand-ins.S, one for each function in
 * functions.h). The four are opened, if they are there, when IceCaps itself is loaded: the same moment and cost
 * as with normal linking, before a probe's time limit starts, and before a probe's thread could wait for the
 * loader's lock. From then on each stand-in goes straight to the real function.
 *
 * - The names carry the library's version, and nothing else is searched for. ALSA's and PulseAudio's functions are
 *   looked up in the version that linking binds.
 * - A library that lacks even one function of the list, or has it only in another version, counts as missing as a
 *   whole.
 * - For a missing library every function answers what the real one answers when it fails, so the caller takes
 *   its own error path and reports that part as unknown.
 * - Only a call that comes before IceCaps' constructor, from another library's, opens its library itself, and then
 *   waits for the loader like any dlopen. Several threads may do that at once: the first to finish decides for all.
 * - An opened library is never closed, and a missing one leaves no dlerror() behind: an app that opens IceCaps with
 *   dlopen may look at that.
 * - Everything here is hidden: not exported, and never in the way of an app that uses these libraries itself. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <stddef.h>
#include <unistd.h>

#define HIDDEN __attribute__((visibility("hidden")))

enum { LIB_PW, LIB_ALSA, LIB_PULSE, LIB_XCB, LIBS };
static const char *const FILES[LIBS] = {
    [LIB_PW] = "libpipewire-0.3.so.0",
    [LIB_ALSA] = "libasound.so.2",
    [LIB_PULSE] = "libpulse.so.0",
    [LIB_XCB] = "libxcb.so.1",
};

/* The answers for a missing library. tests/types.cpp checks each against the real function's return type. */
static long nothing(void) { return 0; }
static void *null(void) { return NULL; }
static long no_object(void) { return 0; }
static long pw_error(void) { return -ENOSYS; }
static long alsa_error(void) { return -ENOSYS; } /* not ENOENT, which also means "no such device" */
static long pulse_error(void) { return -19; }    /* -PA_ERR_NOTSUPPORTED */
static long pulse_errno(void) { return 19; }     /* PA_ERR_NOTSUPPORTED */
static long pulse_context_failed(void) { return 5; } /* PA_CONTEXT_FAILED */
static long pulse_cancelled(void) { return 2; }      /* PA_OPERATION_CANCELLED */
static const char *pulse_version(void) { return "0.0.0"; } /* callers read the string unchecked */
static void *xcb_closes_fd(int fd) { /* the real one closes it too, on every path */
    int saved = errno;
    close(fd);
    errno = saved;
    return NULL;
}
static long xcb_error(void) { return 1; }                  /* XCB_CONN_ERROR */
static long xcb_no_request(void) { return 0; }             /* 0 is xcb's own "not sent" */

static const struct {
    const char *name;
    void *missing;
    int lib;
    const char *version; /* NULL: the library has none */
} FUNCTIONS[] = {
#define PW(name, answer) {#name, (void *)answer, LIB_PW, NULL},
#define ALSA(name, answer, version) {#name, (void *)answer, LIB_ALSA, version},
#define PULSE(name, answer, version) {#name, (void *)answer, LIB_PULSE, version},
#define XCB(name, answer) {#name, (void *)answer, LIB_XCB, NULL},
#include "functions.h"
};
enum { COUNT = sizeof FUNCTIONS / sizeof *FUNCTIONS };

/* Where each stand-in jumps; NULL until IceCaps' constructor has run. stand-ins.S reads it. */
HIDDEN void *icecaps_syslibs_target[COUNT];

/* NULL: not decided yet. MISSING: not there, or too old. Otherwise the library's handle. */
static void *decided[LIBS];
static char missing_mark;
#define MISSING ((void *)&missing_mark)

/* As linking binds it: in this version only, or any if the whole library has no versions. */
static void *function(void *h, unsigned i) {
    return FUNCTIONS[i].version ? dlvsym(h, FUNCTIONS[i].name, FUNCTIONS[i].version) : dlsym(h, FUNCTIONS[i].name);
}

static void *library(int lib) {
    void *h = __atomic_load_n(&decided[lib], __ATOMIC_ACQUIRE);
    if (h) return h;
    h = dlopen(FILES[lib], RTLD_NOW | RTLD_LOCAL | RTLD_NODELETE);
    for (unsigned i = 0; h && i < COUNT; i++)
        if (FUNCTIONS[i].lib == lib && !function(h, i)) h = NULL;
    if (!h) h = MISSING;
    void *first = NULL;
    if (!__atomic_compare_exchange_n(&decided[lib], &first, h, 0, __ATOMIC_ACQ_REL, __ATOMIC_ACQUIRE)) h = first;
    return h;
}

/* For scripts/check-syslibs.sh: no constructor, so each library is opened at its first call, and the functions called
 * of a missing one are named. */
#ifdef ICECAPS_SYSLIBS_TRACE
#include <stdio.h>
#define TRACE(i) fprintf(stderr, "syslibs: %s is missing: %s\n", FILES[FUNCTIONS[i].lib], FUNCTIONS[i].name)
#else
#define TRACE(i) (void)0
#endif

/* Function i's target, now and from now on; also from stand-ins.S, for a call before the constructor. */
HIDDEN void *icecaps_syslibs_find(unsigned i) {
    int saved = errno;
    void *h = library(FUNCTIONS[i].lib);
    void *target = h == MISSING ? NULL : function(h, i);
    if (!target) {
        TRACE(i);
        target = FUNCTIONS[i].missing;
    }
    __atomic_store_n(&icecaps_syslibs_target[i], target, __ATOMIC_RELEASE);
    dlerror();
    errno = saved;
    return target;
}

#ifndef ICECAPS_SYSLIBS_TRACE
__attribute__((constructor)) static void open_all(void) {
    for (unsigned i = 0; i < COUNT; i++) icecaps_syslibs_find(i);
}
#endif
