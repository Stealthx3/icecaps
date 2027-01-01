/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* x11.c — what container.sh needs to check IceCaps' X11 connections, which share libXau and SIGPIPE with the app.
 * Built twice:
 * - a program:
 *     x11 hang-up SOCKET   an X server that closes each connection after 20 ms, like one that is just stopping
 *     x11 own N            N X11 connections at once without IceCaps: the control, which has to fail
 * - with -DPRELOAD, a library for LD_PRELOAD that makes a fault show on every run, $SLOW says which:
 *   - SLOW=auth: it takes the place of libXau's XauGetBestAuthByAddr(), which libxcb calls for each connection. The real one keeps
 *     the path of .Xauthority in one buffer and replaces that without a lock, so two calls at once damage the app's
 *     memory. This one takes 50 ms, says that it was asked, and ends the process (66) when a second thread calls it meanwhile. (Not
 *     XauFileName itself: libXau's calls to its own functions can't be replaced in Ubuntu's build.)
 *   - SLOW=write: it waits 50 ms before each write to an X server. libxcb looks for a hang-up just before it writes, so only one
 *     between the two gives SIGPIPE; a server that closes after 20 ms does it then. It says so for each write. */
#ifdef PRELOAD
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdatomic.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/uio.h>
#include <sys/un.h>
#include <unistd.h>
static int slow(const char *what) {
    const char *s = getenv("SLOW");
    return s && !strcmp(s, what);
}
void *XauGetBestAuthByAddr(void);
void *XauGetBestAuthByAddr(void) {
    static atomic_int inside;
    if (!slow("auth")) return NULL;
    if (atomic_fetch_add(&inside, 1)) {
        static const char why[] = "XauGetBestAuthByAddr: called by two threads at once\n";
        (void)!write(2, why, sizeof why - 1);
        _exit(66);
    }
    static const char asked[] = "libXau was asked\n";
    (void)!write(2, asked, sizeof asked - 1);
    usleep(50000);
    atomic_fetch_sub(&inside, 1);
    return NULL; /* no login data */
}
static void wait_if_x(int s) {
    static const char delayed[] = "a write to the X server was delayed\n";
    struct sockaddr_un a = {0};
    socklen_t n = sizeof a;
    if (!slow("write") || getpeername(s, (struct sockaddr *)&a, &n) || a.sun_family != AF_UNIX || !strstr(a.sun_path, ".X11-unix")) return;
    (void)!write(2, delayed, sizeof delayed - 1);
    usleep(50000);
}
ssize_t sendmsg(int s, const struct msghdr *m, int flags) {
    ssize_t (*next)(int, const struct msghdr *, int);
    *(void **)&next = dlsym(RTLD_NEXT, "sendmsg");
    wait_if_x(s);
    return next(s, m, flags);
}
ssize_t writev(int s, const struct iovec *v, int n) {
    ssize_t (*next)(int, const struct iovec *, int);
    *(void **)&next = dlsym(RTLD_NEXT, "writev");
    wait_if_x(s);
    return next(s, v, n);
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
        for (;;) {
            int c = accept(s, NULL, NULL);
            usleep(20000);
            close(c);
        }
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
