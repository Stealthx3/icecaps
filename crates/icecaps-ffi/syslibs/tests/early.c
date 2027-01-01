/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* A library whose constructor probes without a time limit. */
#include <stdio.h>
#include "icecaps.h"

__attribute__((constructor)) static void early(void) {
    icecaps_context *ctx = icecaps_context_new();
    icecaps_snapshot *s = icecaps_probe(ctx, NULL, "{\"audio\":{\"deadline_ms\":0},\"display\":{\"deadline_ms\":0},\"input\":{\"deadline_ms\":0}}");
    puts(s ? "came back" : "no snapshot");
    fflush(stdout);
    icecaps_snapshot_free(s);
    icecaps_context_free(ctx);
}
