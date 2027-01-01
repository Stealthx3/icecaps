/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* IceCaps doesn't link libpipewire, libasound, libpulse and libxcb: on a system without one of them it
 * wouldn't load at all. scripts/link-gcc.sh links these stand-ins instead (stand-ins.S, one for each function in
 * functions.h). The first call of a function opens its library and from then on goes straight to the real
 * function.
 *
 * - The names carry the library's version, and nothing else is searched for.
 * - A library that lacks even one function of the list is too old, and counts as missing as a whole.
 * - For a missing library every function answers what the real one answers when it fails, so the caller takes
 *   its own error path and reports that part as unknown.
 * - Whether a library is there is decided once per process, also when several threads ask at once. There is no lock:
 *   the first thread to finish decides for all, so a call can't hang behind another thread's dlopen.
 * - An opened library is never closed.
 * - Everything here is hidden: not exported, and never in the way of an app that uses these libraries itself. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <stddef.h>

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
static long xcb_error(void) { return 1; }                  /* XCB_CONN_ERROR */
static long xcb_no_request(void) { return 0; }             /* 0 is xcb's own "not sent" */

static const struct {
    const char *name;
    void *missing;
    int lib;
} FUNCTIONS[] = {
#define PW(name, answer) {#name, (void *)answer, LIB_PW},
#define ALSA(name, answer) {#name, (void *)answer, LIB_ALSA},
#define PULSE(name, answer) {#name, (void *)answer, LIB_PULSE},
#define XCB(name, answer) {#name, (void *)answer, LIB_XCB},
#include "functions.h"
};
enum { COUNT = sizeof FUNCTIONS / sizeof *FUNCTIONS };

/* Where each stand-in jumps; NULL until its first call. stand-ins.S reads it. */
HIDDEN void *icecaps_syslibs_target[COUNT];

/* NULL: not decided yet. MISSING: not there, or too old. Otherwise the library's handle. */
static void *decided[LIBS];
static char missing_mark;
#define MISSING ((void *)&missing_mark)

static void *library(int lib) {
    void *h = __atomic_load_n(&decided[lib], __ATOMIC_ACQUIRE);
    if (h) return h;
    h = dlopen(FILES[lib], RTLD_NOW | RTLD_LOCAL | RTLD_NODELETE);
    for (unsigned i = 0; h && i < COUNT; i++)
        if (FUNCTIONS[i].lib == lib && !dlsym(h, FUNCTIONS[i].name)) h = NULL;
    if (!h) h = MISSING;
    void *first = NULL;
    if (!__atomic_compare_exchange_n(&decided[lib], &first, h, 0, __ATOMIC_ACQ_REL, __ATOMIC_ACQUIRE)) h = first;
    return h;
}

#ifdef ICECAPS_SYSLIBS_TRACE /* for scripts/check-syslibs.sh: which functions are called of a missing library */
#include <stdio.h>
#define TRACE(i) fprintf(stderr, "syslibs: %s is missing: %s\n", FILES[FUNCTIONS[i].lib], FUNCTIONS[i].name)
#else
#define TRACE(i) (void)0
#endif

/* The first call of function i, from stand-ins.S: where to go, now and from now on. */
HIDDEN void *icecaps_syslibs_find(unsigned i) {
    int saved = errno;
    void *h = library(FUNCTIONS[i].lib);
    void *target = h == MISSING ? NULL : dlsym(h, FUNCTIONS[i].name);
    if (!target) {
        TRACE(i);
        target = FUNCTIONS[i].missing;
    }
    __atomic_store_n(&icecaps_syslibs_target[i], target, __ATOMIC_RELEASE);
    errno = saved;
    return target;
}
