#!/usr/bin/env python3
# SPDX-License-Identifier: LGPL-2.1-or-later
"""edid_facts.py — the reference decoder for IceCaps' EDID parity vectors. Python 3 stdlib only.

It writes the expected answers in parity/expected/: the facts both AudioCaps' and DisplayCaps'
EDID parsers must report for each vector (schema: parity/schema/icecaps-parity-edid-facts-v1.json,
described in parity/README.md). It is written from VESA E-EDID 1.4, CTA-861-H and the HDMI 1.4b /
2.1 vendor-specific data blocks, not from either library's code, so the expected answers are an
independent opinion. Where the libraries define a value themselves (the sink key), the definition
is quoted in a comment.

  edid_facts.py FILE.bin [NAME]   prints the facts for one EDID as JSON
"""
import hashlib
import json
import sys

SCHEMA = "icecaps-parity-edid-facts-v1"
BLOCK = 128
HEADER = bytes([0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00])
SAD_RATES_HZ = [32000, 44100, 48000, 88200, 96000, 176400, 192000]
OUI_HDMI = 0x000C03         # HDMI Licensing, LLC (HDMI 1.4b section 8.3.2)
OUI_HDMI_FORUM = 0xC45DD8   # HDMI Forum (HDMI 2.1 section 10.3.2)
DESCRIPTORS = (54, 72, 90, 108)


def hex16(v):
    return f"0x{v:04x}"


def checksum_ok(block):
    return sum(block) % 256 == 0


def pnp(be):
    """Three-letter manufacturer code from EDID bytes 8-9 (big-endian, 5 bits per letter, 1 = A).
    None when any letter is outside A-Z."""
    letters = [(be >> s) & 0x1F for s in (10, 5, 0)]
    if not all(1 <= v <= 26 for v in letters):
        return None
    return "".join(chr(64 + v) for v in letters)


def descriptor_text(d):
    """Text of a display descriptor (bytes 5-17): up to the first line feed, trailing spaces cut."""
    t = d[5:18]
    if b"\n" in t:
        t = t[: t.index(b"\n")]
    return t.decode("latin-1").rstrip(" ")


def serial_for_key(b):
    """The serial the sink key hashes. AudioCaps 1.x defines it (assemble/sink.rs, `edid_serial`)
    as the numeric serial (bytes 12-15, little-endian) when non-zero, then every serial-number
    descriptor (tag 0xFF) that is not empty or the redaction marker REDACTED, joined by '/'."""
    parts = []
    n = int.from_bytes(b[12:16], "little")
    if n:
        parts.append(str(n))
    for off in DESCRIPTORS:
        d = b[off:off + 18]
        if d[:4] == bytes([0, 0, 0, 0xFF]):
            s = descriptor_text(d).strip()
            if s and s != "REDACTED":
                parts.append(s)
    return "/".join(parts) if parts else None


def sink_key(mfg_be, product, serial):
    """AudioCaps 1.x's sink key (assemble/sink.rs), copied into DisplayCaps as `sink_key`:
    `<PNP>-<product as 4 hex digits>-<first 8 bytes of SHA-256(serial) in hex>`, or without the
    serial part when there is no serial, or `<raw manufacturer hex>-<product hex>` when the
    manufacturer id is not a valid PNP code. The raw manufacturer is EDID bytes 8-9 read
    little-endian, as the ELD carries them."""
    code = pnp(mfg_be)
    if code is None:
        raw = ((mfg_be & 0xFF) << 8) | (mfg_be >> 8)
        return f"{raw:04x}-{product:04x}"
    if serial is None:
        return f"{code}-{product:04x}"
    return f"{code}-{product:04x}-{hashlib.sha256(serial.encode()).hexdigest()[:16]}"


def sad_facts(raw):
    """One CTA-861 Short Audio Descriptor (CTA-861-H section 7.5.2)."""
    code = (raw[0] >> 3) & 0x0F
    f = {
        "raw": raw.hex(),
        "format_code": code,
        "channels": (raw[0] & 0x07) + 1,
        "rates_hz": [r for i, r in enumerate(SAD_RATES_HZ) if raw[1] & (1 << i)],
        "lpcm_bit_depths": [d for i, d in enumerate((16, 20, 24)) if raw[2] & (1 << i)] if code == 1 else [],
        "max_bitrate_kbps": raw[2] * 8 if 2 <= code <= 8 and raw[2] else None,
    }
    return f


def latency(v):
    """HDMI VSDB latency byte (range: parity/README.md, set 1.2): 0 = not given, 1 to 251 = (v-1)*2 ms (0 to
    500 ms), 252 to 254 = reserved, so no latency is given either, 255 = no audio/video on this path."""
    if v == 0 or 252 <= v <= 254:
        return None
    if v == 255:
        return "not_supported"
    return {"ms": (v - 1) * 2}


def hdmi_vsdb(p):
    """HDMI 1.4b VSDB payload, OUI included (p[0:3])."""
    at = lambda i: p[i] if i < len(p) else None
    h = {
        "physical_address": hex16((p[3] << 8) | p[4]) if len(p) >= 5 else "0xffff",
        "supports_ai": bool(at(5) is not None and at(5) & 0x80),
        "max_tmds_mhz": at(6) * 5 if at(6) else None,
        "video_latency": None,
        "audio_latency": None,
    }
    if at(7) is not None and at(7) & 0x80:          # Latency_Fields_Present
        h["video_latency"] = latency(at(8)) if at(8) is not None else None
        h["audio_latency"] = latency(at(9)) if at(9) is not None else None
    return h


def hf_vsdb(p):
    """HDMI Forum VSDB payload, OUI included (HDMI 2.1 table 10-6)."""
    at = lambda i: p[i] if i < len(p) else 0
    return {
        "version": at(3),
        "max_tmds_mhz": at(4) * 5,
        "scdc": bool(at(5) & 0x80),
        "max_frl_rate": at(6) >> 4,
    }


def cta_block(blk, index):
    """One CTA-861 extension block (CTA-861-H section 7)."""
    c = {"block": index, "revision": blk[1], "checksum_ok": checksum_ok(blk),
         "basic_audio": bool(blk[3] & 0x40), "truncated": False,
         "vendor_ouis": [], "extended_tags": []}
    sads, speakers, hdmi, hf = [], None, None, None
    d = blk[2]                                   # offset of the first DTD; 0 = no data blocks
    end = 4 if d == 0 else min(d, BLOCK)
    if d != 0 and (d < 4 or d > BLOCK):
        c["truncated"] = True
    i = 4
    while i < end:
        tag, n = blk[i] >> 5, blk[i] & 0x1F
        start = i + 1
        if start + n > end:
            c["truncated"] = True
            break
        p = blk[start:start + n]
        if tag == 1:                              # audio data block: SADs, 3 bytes each
            sads += [p[j:j + 3] for j in range(0, n - n % 3, 3)]
        elif tag == 3 and n >= 3:                 # vendor-specific data block
            oui = p[0] | (p[1] << 8) | (p[2] << 16)
            c["vendor_ouis"].append(f"0x{oui:06x}")
            if oui == OUI_HDMI and hdmi is None:
                hdmi = hdmi_vsdb(p)
            elif oui == OUI_HDMI_FORUM and hf is None:
                hf = hf_vsdb(p)
        elif tag == 4 and n >= 1:                 # speaker allocation data block (3 bytes)
            speakers = bytes(p[:3]).ljust(3, b"\0")
        elif tag == 7 and n >= 1:                 # extended tag
            c["extended_tags"].append(p[0])
        i = start + n
    return c, sads, speakers, hdmi, hf


def facts(b, name):
    out = {"schema": SCHEMA, "vector": name}
    if len(b) == 0:
        out["result"] = "empty"
        return out
    if len(b) < BLOCK:
        out["result"] = "too_short"
        return out
    if b[:8] != HEADER:
        out["result"] = "bad_header"
        return out
    out["result"] = "ok"
    mfg = (b[8] << 8) | b[9]
    product = b[10] | (b[11] << 8)
    names = [descriptor_text(b[o:o + 18]) for o in DESCRIPTORS
             if b[o] == 0 and b[o + 1] == 0 and b[o + 3] == 0xFC]
    ext_count = b[126]
    present = min(ext_count, len(b) // BLOCK - 1)
    tags, ctas, sads, speakers, hdmi, hf = [], [], [], None, None, None
    for i in range(1, present + 1):
        blk = b[i * BLOCK:(i + 1) * BLOCK]
        tags.append(blk[0])
        if blk[0] == 0x02:
            c, s, sp, h, f = cta_block(blk, i)
            ctas.append(c)
            sads += s
            speakers = speakers if speakers is not None else sp
            hdmi = hdmi if hdmi is not None else h
            hf = hf if hf is not None else f
    out["identity"] = {
        "edid_version": f"{b[18]}.{b[19]}",
        "manufacturer_id": hex16(mfg),
        "manufacturer_pnp": pnp(mfg),
        "product_code": product,
        "week": b[16],
        "year": 1990 + b[17],
        "name": names[-1] if names else None,
        "sink_key": sink_key(mfg, product, serial_for_key(b)),
    }
    out["structure"] = {
        "length": len(b),
        "extension_count": ext_count,
        "missing_extensions": ext_count - present,
        "base_checksum_ok": checksum_ok(b[:BLOCK]),
        "extension_tags": sorted(f"0x{t:02x}" for t in tags),
        "cta_blocks": ctas,
    }
    out["audio"] = {
        "sads": [sad_facts(bytes(s)) for s in sads],
        "speaker_allocation": speakers.hex() if speakers is not None else None,
    }
    out["hdmi"] = hdmi
    out["hdmi_forum"] = hf
    return out


def main(argv):
    if len(argv) not in (2, 3):
        print(__doc__, file=sys.stderr)
        return 2
    name = argv[2] if len(argv) == 3 else argv[1].rsplit("/", 1)[-1].removesuffix(".bin")
    print(json.dumps(facts(open(argv[1], "rb").read(), name), indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
