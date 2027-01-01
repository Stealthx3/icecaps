/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* x11.c — what container.sh needs to check IceCaps' X11 connections, which share libXau and SIGPIPE with the app.
 * Built twice:
 * - a program:
 *     x11 hang-up SOCKET   an X server that closes each connection at once, like one that is just stopping
 *     x11 own              four X11 connections at once without IceCaps: the control, which has to fail
 * - with -DPRELOAD, a library for LD_PRELOAD. It takes the place of libXau's XauFileName(), which keeps the path of
 *   .Xauthority in one buffer and replaces that without a lock, so two calls at once damage the app's memory. This one
 *   takes 50 ms and ends the process when a second thread calls it meanwhile. */
#include <stdlib.h>
#include <unistd.h>
#ifdef PRELOAD
#include <stdatomic.h>
char *XauFileName(void);
char *XauFileName(void) {
    static atomic_int inside;
    static char none[] = "/nonexistent/.Xauthority";
    char *set = getenv("XAUTHORITY");
    if (set) return set;
    if (atomic_fetch_add(&inside, 1)) {
        static const char why[] = "XauFileName: called by two threads at once\n";
        (void)!write(2, why, sizeof why - 1);
        _exit(66);
    }
    usleep(50000);
    atomic_fetch_sub(&inside, 1);
    return none;
}
#else
#include <pthread.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/un.h>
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
    if (argc == 2 && !strcmp(argv[1], "own")) {
        pthread_t t[4];
        pthread_barrier_init(&start, NULL, 4);
        for (int k = 0; k < 4; k++) pthread_create(&t[k], NULL, own, NULL);
        for (int k = 0; k < 4; k++) pthread_join(t[k], NULL);
        return 0;
    }
    return 2;
}
#endif
