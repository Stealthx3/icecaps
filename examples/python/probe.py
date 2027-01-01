#!/usr/bin/env python3
# SPDX-License-Identifier: LGPL-2.1-or-later
# Adapted from AudioCaps v1.1.3 examples/python/probe.py (commit e9dfe6d).
"""IceCaps from Python with ctypes (no binding package; bundle libicecaps.so.1 with the app).
Same output as probe.c.

Run: ICECAPS_LIB=target/release/libicecaps.so python3 examples/python/probe.py COMBINED_FIXTURE_DIR
"""
import ctypes as C
import json
import os
import sys

lib = C.CDLL(os.environ.get("ICECAPS_LIB", "libicecaps.so.1"))
P, S = C.c_void_p, C.c_char_p


def sig(name, restype, *argtypes):
    f = getattr(lib, name)
    f.restype, f.argtypes = restype, list(argtypes)


for p in ("icecaps", "ac", "dc", "inc"):
    sig(f"{p}_abi_version", C.c_uint32)
    sig(f"{p}_schema_version", S)
    sig(f"{p}_last_error", S)
    sig(f"{p}_string_free", None, P)  # owned strings come back as c_void_p so they can be freed
sig("icecaps_version", S)
sig("icecaps_context_new_fixture", P, S)
sig("icecaps_context_free", None, P)
sig("icecaps_probe", P, P, S, S)
sig("icecaps_snapshot_free", None, P)
sig("icecaps_snapshot_generation", C.c_uint64, P)
for part in ("audio", "display", "input"):
    sig(f"icecaps_{part}", P, P)
sig("icecaps_links_json", P, P)
sig("icecaps_snapshot_json", P, P)
sig("icecaps_can_play", C.c_int, P, S, S, S, S, S, S, C.POINTER(P))
for p in ("ac", "dc", "inc"):
    sig(f"{p}_context_new_fixture", P, S)
    sig(f"{p}_context_free", None, P)
    sig(f"{p}_probe", P, P, S, S)
    sig(f"{p}_snapshot_free", None, P)
    sig(f"{p}_snapshot_generation", C.c_uint64, P)
    sig(f"{p}_snapshot_json", P, P)
sig("ac_snapshot_endpoint_count", C.c_size_t, P)
sig("ac_snapshot_endpoint_id", S, P, C.c_size_t)
sig("ac_can_play", C.c_int, P, S, S, S, C.POINTER(P))
sig("dc_snapshot_endpoint_count", C.c_size_t, P)
sig("dc_snapshot_endpoint_id", S, P, C.c_size_t)
sig("inc_snapshot_device_count", C.c_size_t, P)
sig("inc_snapshot_device_id", S, P, C.c_size_t)

OPTIONS = b'{"audio":{"deadline_ms":0},"display":{"deadline_ms":0},"input":{"deadline_ms":0}}'
ONE = b'{"deadline_ms":0}'
ANSWER = ["error", "unknown", "no", "yes"]


def own(ptr, prefix):
    s = C.cast(ptr, C.c_char_p).value.decode() if ptr else ""
    getattr(lib, f"{prefix}_string_free")(ptr)
    return s


def film(snap, audio_id, display_id):
    """Can this film play on an audio output and a display? None for the display means the one the
    bundle links to that output. The second value is False when there is none (analog output, or two
    connected displays of one model): list the displays, let the user choose, and pass that id."""
    why = P()
    a = lib.icecaps_can_play(snap, audio_id, display_id, b"pipe_wire", b'{"codec":"ac3"}', None,
                             b'{"width":3840,"height":2160,"frame_rate_millihz":23976}', C.byref(why))
    reasons = own(why, "icecaps")
    return a, not reasons or json.loads(reasons)["display_id"] is not None


def films(snap):
    audio, display = lib.icecaps_audio(snap), lib.icecaps_display(snap)
    if not audio or not display:
        return
    outputs = [lib.ac_snapshot_endpoint_id(audio, k) for k in range(lib.ac_snapshot_endpoint_count(audio))]
    linked = 0
    for eid in outputs:
        a, has_display = film(snap, eid, None)
        if not has_display:
            continue
        linked += 1
        print(f"film on {eid.decode()} and its linked display: {ANSWER[a + 2]}")
    if linked or not outputs:
        return
    for k in range(lib.dc_snapshot_endpoint_count(display)):
        chosen = lib.dc_snapshot_endpoint_id(display, k)
        print(f"film on {outputs[0].decode()} and {chosen.decode()}: {ANSWER[film(snap, outputs[0], chosen)[0] + 2]}")


def same_as_direct(d, snap):
    for part, p in (("audio", "ac"), ("display", "dc"), ("input", "inc")):
        ctx = getattr(lib, f"{p}_context_new_fixture")(os.path.join(d, part).encode())
        mine = getattr(lib, f"icecaps_{part}")(snap)
        if ctx and mine:
            s = getattr(lib, f"{p}_probe")(ctx, None, ONE)
            x = own(getattr(lib, f"{p}_snapshot_json")(s), p)
            y = own(getattr(lib, f"{p}_snapshot_json")(mine), p)
            print(f"{part} pass-through {'identical' if x == y else 'DIFFERENT'}")
            getattr(lib, f"{p}_snapshot_free")(s)
        getattr(lib, f"{p}_context_free")(ctx)


def main(argv):
    print(f"icecaps {lib.icecaps_version().decode()} abi {lib.icecaps_abi_version()} "
          f"schema {lib.icecaps_schema_version().decode()}")
    for name, p in (("audiocaps", "ac"), ("displaycaps", "dc"), ("inputcaps", "inc")):
        print(f"{name} abi {getattr(lib, p + '_abi_version')()} "
              f"schema {getattr(lib, p + '_schema_version')().decode()}")
    if len(argv) < 2:
        print("usage: probe.py COMBINED_FIXTURE_DIR", file=sys.stderr)
        return 2
    ctx = lib.icecaps_context_new_fixture(argv[1].encode())
    if not ctx:
        print(f"context: {lib.icecaps_last_error().decode()}", file=sys.stderr)
        return 1
    snap = lib.icecaps_probe(ctx, None, OPTIONS)
    if not snap:
        print(f"probe: {lib.icecaps_last_error().decode()}", file=sys.stderr)
        return 1
    print(f"generation {lib.icecaps_snapshot_generation(snap)}")
    audio = lib.icecaps_audio(snap)
    if audio:
        n = lib.ac_snapshot_endpoint_count(audio)
        print(f"audio generation {lib.ac_snapshot_generation(audio)} endpoints {n}")
        for k in range(n):
            eid = lib.ac_snapshot_endpoint_id(audio, k)
            reason = P()
            a = lib.ac_can_play(audio, eid, b"pipe_wire", b'{"codec":"ac3"}', C.byref(reason))
            print(f"  {eid.decode()} ac3 {ANSWER[a + 2]}")
            lib.ac_string_free(reason)
    display = lib.icecaps_display(snap)
    if display:
        n = lib.dc_snapshot_endpoint_count(display)
        print(f"display generation {lib.dc_snapshot_generation(display)} endpoints {n}")
        for k in range(n):
            print(f"  {lib.dc_snapshot_endpoint_id(display, k).decode()}")
    inp = lib.icecaps_input(snap)
    if inp:
        n = lib.inc_snapshot_device_count(inp)
        print(f"input generation {lib.inc_snapshot_generation(inp)} devices {n}")
        for k in range(n):
            print(f"  {lib.inc_snapshot_device_id(inp, k).decode()}")
    films(snap)
    print(f"links {own(lib.icecaps_links_json(snap), 'icecaps')}")
    print(f"combined_bytes {len(own(lib.icecaps_snapshot_json(snap), 'icecaps').encode())}")
    same_as_direct(argv[1], snap)
    lib.icecaps_snapshot_free(snap)
    lib.icecaps_context_free(ctx)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
