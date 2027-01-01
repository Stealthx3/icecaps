/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* A library whose constructor probes, with the options in $EARLY (none: the default limits). */
#include <stdio.h>
#include <stdlib.h>
#include "icecaps.h"

__attribute__((constructor)) static void early(void) {
    icecaps_context *ctx = icecaps_context_new();
    icecaps_snapshot *s = icecaps_probe(ctx, NULL, getenv("EARLY"));
    puts(s ? "came back" : "no snapshot");
    fflush(stdout);
    icecaps_snapshot_free(s);
    icecaps_context_free(ctx);
}
