/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* unit PW ALSA PULSE XCB (each "there" or "missing"): calls every stand-in from eight threads that start together,
 * against the imitations in LD_LIBRARY_PATH. A library that is there must get each call, with its arguments; a
 * missing one must give its failure answer, and nothing that looks like success. Each stand-in is also called once
 * before IceCaps' own constructor. With -DICECAPS_SYSLIBS_TRACE there is none, and the eight threads open the
 * libraries. */
#include <errno.h>
#include <pthread.h>
#include <stdio.h>
#include <string.h>
#define ALL(name) extern const char *name(long, long, long, long, long, long, double, double, long, long);
#define PW(name, answer) ALL(name)
#define ALSA(name, answer, version) ALL(name)
#define PULSE(name, answer, version) ALL(name)
#define XCB(name, answer) ALL(name)
#include "../functions.h"
#undef PW
#undef ALSA
#undef PULSE
#undef XCB
static const struct { const char *name, *answer; const char *(*f)(long, long, long, long, long, long, double, double, long, long); int lib; } F[] = {
#define PW(name, answer) {#name, #answer, name, 0},
#define ALSA(name, answer, version) {#name, #answer, name, 1},
#define PULSE(name, answer, version) {#name, #answer, name, 2},
#define XCB(name, answer) {#name, #answer, name, 3},
#include "../functions.h"
};
enum { N = sizeof F / sizeof *F, THREADS = 8 };
static int there[4], bad;
static pthread_barrier_t start;

static int as_it_should(const char *answer, const char *got) {
    long v = (long)got;
    if (!strcmp(answer, "nothing") || !strcmp(answer, "no_object") || !strcmp(answer, "null") || !strcmp(answer, "xcb_no_request")) return v == 0;
    if (!strcmp(answer, "alsa_error") || !strcmp(answer, "pulse_error") || !strcmp(answer, "pw_error")) return v < 0 && (int)v < 0;
    if (!strcmp(answer, "pulse_errno") || !strcmp(answer, "xcb_error")) return v > 0;
    if (!strcmp(answer, "pulse_context_failed")) return v == 5;
    if (!strcmp(answer, "pulse_cancelled")) return v == 2;
    if (!strcmp(answer, "pulse_version")) return !strcmp(got, "0.0.0");
    return 0;
}

#ifndef ICECAPS_SYSLIBS_TRACE
static const char *early[N];
__attribute__((constructor(101))) static void before(void) {
    for (int i = 0; i < N; i++) early[i] = F[i].f(1, 2, 3, 4, 5, 6, 1.5, 2.5, 7, 8);
}
#endif

static void *all(void *arg) {
    long t = (long)arg;
    pthread_barrier_wait(&start);
    for (int round = 0; round < 3; round++)
        for (int k = 0; k < N; k++) {
            int i = (int)((k + t * N / THREADS * (t % 2)) % N); /* half start together, half elsewhere */
            errno = 77;
            const char *got = F[i].f(1, 2, 3, 4, 5, 6, 1.5, 2.5, 7, 8);
            int ok = there[F[i].lib] ? !strcmp(got, F[i].name) : as_it_should(F[i].answer, got);
            if (!ok || errno != 77) {
                printf("  %s: wrong answer%s\n", F[i].name, errno != 77 ? " (errno changed)" : "");
                __atomic_store_n(&bad, 1, __ATOMIC_RELAXED);
            }
        }
    return NULL;
}

int main(int argc, char **argv) {
    if (argc != 5) return 2;
    for (int l = 0; l < 4; l++) there[l] = !strcmp(argv[l + 1], "there");
#ifndef ICECAPS_SYSLIBS_TRACE
    for (int i = 0; i < N; i++)
        if (there[F[i].lib] ? strcmp(early[i], F[i].name) : !as_it_should(F[i].answer, early[i])) {
            printf("  %s: wrong answer before the constructor\n", F[i].name);
            bad = 1;
        }
#endif
    pthread_t t[THREADS];
    pthread_barrier_init(&start, NULL, THREADS);
    for (long k = 0; k < THREADS; k++) pthread_create(&t[k], NULL, all, (void *)k);
    for (int k = 0; k < THREADS; k++) pthread_join(t[k], NULL);
    pthread_barrier_destroy(&start);
    return bad;
}
