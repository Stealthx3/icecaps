/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* x11.c — what container.sh needs to check IceCaps' X11 connections, which share libXau and SIGPIPE with the app.
 * Built twice:
 * - a program:
 *     x11 hang-up SOCKET   an X server that closes each connection at once, like one that is just stopping
 *     x11 own N            N X11 connections at once without IceCaps: the control, which has to fail
 * - with -DPRELOAD, a library for LD_PRELOAD that makes both faults show on every run:
 *   - It takes the place of libXau's XauGetBestAuthByAddr(), which libxcb calls for each connection. The real one keeps
 *     the path of .Xauthority in one buffer and replaces that without a lock, so two calls at once damage the app's
 *     memory. This one takes 50 ms and ends the process (66) when a second thread calls it meanwhile. (Not
 *     XauFileName itself: libXau's calls to its own functions can't be replaced in Ubuntu's build.)
 *   - After connect() to an X server it waits 50 ms, so that a server that hangs up has done so before the first write. */
#ifdef PRELOAD
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdatomic.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>
void *XauGetBestAuthByAddr(void);
void *XauGetBestAuthByAddr(void) {
    static atomic_int inside;
    if (atomic_fetch_add(&inside, 1)) {
        static const char why[] = "XauGetBestAuthByAddr: called by two threads at once\n";
        (void)!write(2, why, sizeof why - 1);
        _exit(66);
    }
    usleep(50000);
    atomic_fetch_sub(&inside, 1);
    return NULL; /* no login data */
}
int connect(int s, const struct sockaddr *a, socklen_t n) {
    int (*next)(int, const struct sockaddr *, socklen_t);
    *(void **)&next = dlsym(RTLD_NEXT, "connect");
    int r = next(s, a, n);
    if (!r && a->sa_family == AF_UNIX && strstr(((const struct sockaddr_un *)a)->sun_path, ".X11-unix")) usleep(50000);
    return r;
}
#else
#include <pthread.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>
#include <xcb/xcb.h>
static pthread_barrier_t start;
static void *own(void *x) {
    pthread_barrier_wait(&start);
    xcb_disconnect(xcb_connect(NULL, NULL));
    return x;
}
int main(int argc, char **argv) {
    if (argc == 3 && !strcmp(argv[1], "hang-up")) {
        struct sockaddr_un a = {.sun_family = AF_UNIX};
        int s = socket(AF_UNIX, SOCK_STREAM, 0);
        strncpy(a.sun_path, argv[2], sizeof a.sun_path - 1);
        if (bind(s, (struct sockaddr *)&a, sizeof a) || listen(s, 64)) return 3;
        for (;;) close(accept(s, NULL, NULL));
    }
    int n = argc == 3 && !strcmp(argv[1], "own") ? atoi(argv[2]) : 0;
    if (n > 0 && n <= 8) {
        pthread_t t[8];
        pthread_barrier_init(&start, NULL, (unsigned)n);
        for (int k = 0; k < n; k++) pthread_create(&t[k], NULL, own, NULL);
        for (int k = 0; k < n; k++) pthread_join(t[k], NULL);
        return 0;
    }
    return 2;
}
#endif
