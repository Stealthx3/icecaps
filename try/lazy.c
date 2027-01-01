/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* Experiment: stand-ins for the functions IceCaps' parts import from libpipewire, libpulse, libasound and
 * libxcb. Each jumps to the real function, whose library is opened at the first call. When the library
 * (or the function) is missing, the call fails the way the real one reports a failure. x86-64 only. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <stddef.h>
#include <string.h>

enum { PW, ALSA, PULSE, XCB };
static const char *const FILES[] = {"libpipewire-0.3.so.0", "libasound.so.2", "libpulse.so.0", "libxcb.so.1"};

enum {
#define F(n, l) I_##n,
#include "imports.h"
#undef F
    COUNT
};
static const struct { const char *name; int lib; } FN[COUNT] = {
#define F(n, l) {#n, l},
#include "imports.h"
#undef F
};
__attribute__((visibility("hidden"))) void *icecaps_lazy_ptr[COUNT];

static void *fail_null(void) { return NULL; }
static int fail_one(void) { return 1; }
static int fail_errno(void) { errno = ELIBACC; return -ELIBACC; }
static const char *fail_version(void) { return "0.0.0"; }

static void *fallback(const char *n) {
    static const char *const opens[] = {"snd_config_update", "snd_config_update_ref", "snd_ctl_open",
                                        "snd_hctl_open", "snd_output_buffer_open", "snd_pcm_open"};
    for (size_t k = 0; k < sizeof opens / sizeof *opens; k++)
        if (!strcmp(n, opens[k])) return (void *)fail_errno;
    if (!strcmp(n, "xcb_connection_has_error")) return (void *)fail_one;
    if (!strcmp(n, "pa_get_library_version")) return (void *)fail_version;
    return (void *)fail_null;
}

__attribute__((visibility("hidden"), used)) void *icecaps_lazy_load(unsigned i) {
    int saved = errno;
    void *h = dlopen(FILES[FN[i].lib], RTLD_LAZY | RTLD_LOCAL | RTLD_NODELETE);
    void *p = h ? dlsym(h, FN[i].name) : NULL;
    if (!p) p = fallback(FN[i].name);
    errno = saved;
    __atomic_store_n(&icecaps_lazy_ptr[i], p, __ATOMIC_RELEASE);
    return p;
}

/* Keeps every argument register (and al, for the variadic ones) across the first call. */
__asm__(".pushsection .text\n.type icecaps_lazy_resolve,@function\nicecaps_lazy_resolve:\n"
        "push %rdi\npush %rsi\npush %rdx\npush %rcx\npush %r8\npush %r9\npush %rax\npush %r10\n"
        "sub $136,%rsp\n"
        "movups %xmm0,(%rsp)\nmovups %xmm1,16(%rsp)\nmovups %xmm2,32(%rsp)\nmovups %xmm3,48(%rsp)\n"
        "movups %xmm4,64(%rsp)\nmovups %xmm5,80(%rsp)\nmovups %xmm6,96(%rsp)\nmovups %xmm7,112(%rsp)\n"
        "mov %r11d,%edi\ncall icecaps_lazy_load\nmov %rax,%r11\n"
        "movups (%rsp),%xmm0\nmovups 16(%rsp),%xmm1\nmovups 32(%rsp),%xmm2\nmovups 48(%rsp),%xmm3\n"
        "movups 64(%rsp),%xmm4\nmovups 80(%rsp),%xmm5\nmovups 96(%rsp),%xmm6\nmovups 112(%rsp),%xmm7\n"
        "add $136,%rsp\n"
        "pop %r10\npop %rax\npop %r9\npop %r8\npop %rcx\npop %rdx\npop %rsi\npop %rdi\njmp *%r11\n"
        ".size icecaps_lazy_resolve,.-icecaps_lazy_resolve\n.popsection\n");

#include "stand-ins.h"
