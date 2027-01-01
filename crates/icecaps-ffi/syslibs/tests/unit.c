/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* unit PW ALSA PULSE XCB (each "there" or "missing"): calls every stand-in from eight threads that start together,
 * against the imitations in LD_LIBRARY_PATH. A library that is there must get each call, with its arguments; a
 * missing one must give its failure answer, and nothing that looks like success. Each stand-in is also called once
 * before IceCaps' own constructor. With -DICECAPS_SYSLIBS_TRACE there is none, and the eight threads open the
 * libraries.
 * xcb_connect_to_fd() takes a descriptor over and closes it also when it fails, so its stand-in has to do that too. */
#include <errno.h>
#include <pthread.h>
#include <stdio.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>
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
    if (!strcmp(answer, "nothing") || !strcmp(answer, "no_object") || !strcmp(answer, "null") || !strcmp(answer, "xcb_closes_fd") || !strcmp(answer, "xcb_no_request")) return v == 0;
    if (!strcmp(answer, "alsa_error") || !strcmp(answer, "pulse_error") || !strcmp(answer, "pw_error")) return v < 0 && (int)v < 0;
    if (!strcmp(answer, "pulse_errno") || !strcmp(answer, "xcb_error")) return v > 0;
    if (!strcmp(answer, "pulse_context_failed")) return v == 5;
    if (!strcmp(answer, "pulse_cancelled")) return v == 2;
    if (!strcmp(answer, "pulse_version")) return !strcmp(got, "0.0.0");
    return 0;
}

/* Calls stand-in i. Without its library, the function that takes a descriptor over gets one end of a socket pair; the other
 * end tells whether it was closed, whatever the other threads open meanwhile. */
static const char *call(int i) {
    int pair[2], hand_over = !there[F[i].lib] && !strcmp(F[i].name, "xcb_connect_to_fd");
    if (hand_over && socketpair(AF_UNIX, SOCK_STREAM, 0, pair)) return "no socket pair";
    errno = 77;
    const char *got = F[i].f(hand_over ? pair[0] : 1, 2, 3, 4, 5, 6, 1.5, 2.5, 7, 8);
    if (hand_over) {
        int saved = errno;
        char c;
        if (recv(pair[1], &c, 1, MSG_DONTWAIT)) {
            close(pair[0]);
            got = "the descriptor was left open";
        }
        close(pair[1]);
        errno = saved;
    }
    return got;
}

static int set_there(int argc, char **argv) {
    for (int l = 0; l < 4 && argc == 5; l++) there[l] = !strcmp(argv[l + 1], "there");
    return argc == 5;
}

#ifndef ICECAPS_SYSLIBS_TRACE
static const char *early[N];
__attribute__((constructor(101))) static void before(int argc, char **argv) {
    if (set_there(argc, argv))
        for (int i = 0; i < N; i++) early[i] = call(i);
}
#endif

static void *all(void *arg) {
    long t = (long)arg;
    pthread_barrier_wait(&start);
    for (int round = 0; round < 3; round++)
        for (int k = 0; k < N; k++) {
            int i = (int)((k + t * N / THREADS * (t % 2)) % N); /* half start together, half elsewhere */
            const char *got = call(i);
            int ok = there[F[i].lib] ? !strcmp(got, F[i].name) : as_it_should(F[i].answer, got);
            if (!ok || errno != 77) {
                printf("  %s: wrong answer%s\n", F[i].name, errno != 77 ? " (errno changed)" : "");
                __atomic_store_n(&bad, 1, __ATOMIC_RELAXED);
            }
        }
    return NULL;
}

int main(int argc, char **argv) {
    if (!set_there(argc, argv)) return 2;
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
