/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* An app that links IceCaps and, for its own use, all four libraries too: each of the functions IceCaps has stand-ins
 * for must be the real one in the app, before and after a probe, and do its work. */
#define _GNU_SOURCE
#include <alsa/asoundlib.h>
#include <dlfcn.h>
#include <pipewire/pipewire.h>
#include <pulse/pulseaudio.h>
#include <stdio.h>
#include <string.h>
#include <xcb/xcb.h>
#include <xcb/xcbext.h>
#include "icecaps.h"

static const struct { const char *name; void *f; const char *file; } F[] = {
#define PW(name, answer) {#name, (void *)name, "libpipewire-0.3.so"},
#define ALSA(name, answer, version) {#name, (void *)name, "libasound.so"},
#define PULSE(name, answer, version) {#name, (void *)name, "libpulse.so"},
#define XCB(name, answer) {#name, (void *)name, "libxcb.so"},
#include "functions.h"
};

static int own(const char *when) {
    int bad = 0;
    for (size_t k = 0; k < sizeof F / sizeof *F; k++) {
        Dl_info d;
        void *next = dlsym(RTLD_DEFAULT, F[k].name);
        if (!dladdr(F[k].f, &d) || !strstr(d.dli_fname, F[k].file) || next != F[k].f) {
            printf("  %s: %s comes from %s\n", when, F[k].name, d.dli_fname ? d.dli_fname : "nowhere");
            bad = 1;
        }
    }
    snd_pcm_t *pcm = NULL;
    if (snd_pcm_open(&pcm, "null", SND_PCM_STREAM_PLAYBACK, 0) || !pcm || snd_pcm_close(pcm)) { printf("  %s: ALSA\n", when); bad = 1; }
    struct pw_main_loop *l = pw_main_loop_new(NULL);
    if (!l) { printf("  %s: PipeWire\n", when); bad = 1; } else pw_main_loop_destroy(l);
    pa_mainloop *m = pa_mainloop_new();
    if (!m) { printf("  %s: PulseAudio\n", when); bad = 1; } else pa_mainloop_free(m);
    xcb_connection_t *x = xcb_connect(NULL, NULL);
    if (xcb_connection_has_error(x)) { printf("  %s: X11\n", when); bad = 1; }
    xcb_disconnect(x);
    return bad;
}

int main(void) {
    pw_init(NULL, NULL);
    int bad = own("before a probe");
    icecaps_context *ctx = icecaps_context_new();
    icecaps_snapshot *s = icecaps_probe(ctx, NULL, NULL);
    if (!s) { puts("  no snapshot"); bad = 1; }
    icecaps_snapshot_free(s);
    icecaps_context_free(ctx);
    bad |= own("after a probe");
    return bad;
}
