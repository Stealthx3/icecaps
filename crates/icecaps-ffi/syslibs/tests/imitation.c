/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* An imitation of one of the four libraries (-DONLY_PW, _ALSA, _PULSE or _XCB): every function of the list returns its
 * own name, if its arguments arrived. With -DNEWER (ALSA and PulseAudio) the version IceCaps was linked for is still
 * there, and the library's default is a later one that answers something else. */
#define PW(name, answer)
#define ALSA(name, answer, version)
#define PULSE(name, answer, version)
#define XCB(name, answer)
#define IMITATE(name)                                                                                      \
    const char *name(long a, long b, long c, long d, long e, long f, double x, double y, long g, long h) { \
        return a == 1 && b == 2 && c == 3 && d == 4 && e == 5 && f == 6 && x == 1.5 && y == 2.5 &&          \
               g == 7 && h == 8 ? #name : "the arguments changed on the way";                             \
    }
#ifdef NEWER
#undef IMITATE
#define IMITATE(name)                                                                                      \
    const char *old_##name(long a, long b, long c, long d, long e, long f, double x, double y, long g, long h) { \
        return a == 1 && b == 2 && c == 3 && d == 4 && e == 5 && f == 6 && x == 1.5 && y == 2.5 &&          \
               g == 7 && h == 8 ? #name : "the arguments changed on the way";                             \
    }                                                                                                      \
    const char *new_##name(void) { return "a later version"; }                                             \
    __asm__(".symver new_" #name "," #name "@@LATER");
#define IMITATE_AT(name, version) IMITATE(name) __asm__(".symver old_" #name "," #name "@" version);
#else
#define IMITATE_AT(name, version) IMITATE(name)
#endif
#if defined ONLY_PW
#undef PW
#define PW(name, answer) IMITATE(name)
#elif defined ONLY_ALSA
#undef ALSA
#define ALSA(name, answer, version) IMITATE_AT(name, version)
#elif defined ONLY_PULSE
#undef PULSE
#define PULSE(name, answer, version) IMITATE_AT(name, version)
#else
#undef XCB
#define XCB(name, answer) IMITATE(name)
#endif
#include <functions.h>
