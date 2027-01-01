/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* An imitation of one of the four libraries (-DONLY_PW, _ALSA, _PULSE or _XCB): every function of the list returns its
 * own name, if its arguments arrived. */
#define PW(name, answer)
#define ALSA(name, answer)
#define PULSE(name, answer)
#define XCB(name, answer)
#define IMITATE(name)                                                                                      \
    const char *name(long a, long b, long c, long d, long e, long f, double x, double y, long g, long h) { \
        return a == 1 && b == 2 && c == 3 && d == 4 && e == 5 && f == 6 && x == 1.5 && y == 2.5 &&          \
               g == 7 && h == 8 ? #name : "the arguments changed on the way";                             \
    }
#if defined ONLY_PW
#undef PW
#define PW(name, answer) IMITATE(name)
#elif defined ONLY_ALSA
#undef ALSA
#define ALSA(name, answer) IMITATE(name)
#elif defined ONLY_PULSE
#undef PULSE
#define PULSE(name, answer) IMITATE(name)
#else
#undef XCB
#define XCB(name, answer) IMITATE(name)
#endif
#include <functions.h>
