# SPDX-License-Identifier: LGPL-2.1-or-later
"""synth.py — the transforms that make the synthetic vectors from a vector already in the set.
Python 3 stdlib only; used by build.py. Each transform takes the base vector's bytes and returns
(new bytes, one-line description for the manifest). They cover what no committed fixture has: the
HDMI latency fields (P3's audio-video sync reads them), a truncated CTA data block collection, a
missing extension block, and the parse errors too_short and bad_header. Nothing here describes a
real device: the values are made up and every vector is named synthetic-*.
"""

BLOCK = 128
OUI_HDMI = bytes([0x03, 0x0C, 0x00])


def _fix(blk):
    blk[127] = (256 - sum(blk[:127]) % 256) % 256


def _hdmi_vsdb(cta):
    """Offset of the HDMI VSDB's header byte in a CTA block."""
    i, d = 4, cta[2]
    while i < d:
        tag, n = cta[i] >> 5, cta[i] & 0x1F
        if tag == 3 and n >= 3 and bytes(cta[i + 1:i + 4]) == OUI_HDMI:
            return i
        i += 1 + n
    raise SystemExit("synth: no HDMI VSDB in the base vector's first CTA block")


def hdmi_latency(b, video, audio, i_video=None, i_audio=None):
    """Sets the HDMI VSDB's latency fields (raw bytes, HDMI 1.4b table 8-16: 0 = not given,
    1 to 251 = ms / 2 + 1, 252 to 254 = reserved, 255 = no video/audio on this path), with the interlaced pair when given.
    The bytes go in after the flags byte, the VSDB and the DTD offset grow, and the same number of
    zero padding bytes leave the end of the block."""
    b = bytearray(b)
    cta = bytearray(b[BLOCK:2 * BLOCK])
    v = _hdmi_vsdb(cta)
    n = cta[v] & 0x1F
    if n < 8:
        raise SystemExit("synth: the HDMI VSDB has no flags byte")
    flags_at = v + 1 + 7                       # payload byte 7: latency / HDMI video flags
    if cta[flags_at] & 0xC0:
        raise SystemExit("synth: the base vector already has latency fields")
    add = bytes([video, audio]) + (bytes([i_video, i_audio]) if i_video is not None else b"")
    cta[flags_at] |= 0x80 | (0x40 if i_video is not None else 0)
    if any(cta[127 - len(add):127]):
        raise SystemExit("synth: no zero padding left at the end of the CTA block")
    d = cta[2]
    if any(cta[d:127]) and d + len(add) > 127:
        raise SystemExit("synth: no room after the data blocks")
    body = cta[:flags_at + 1] + add + cta[flags_at + 1:127 - len(add)]
    cta = bytearray(body + b"\0")
    cta[v] = (cta[v] & 0xE0) | (n + len(add))
    cta[2] = d + len(add)
    _fix(cta)
    b[BLOCK:2 * BLOCK] = cta
    desc = f"HDMI VSDB latency fields set (raw video {video}, audio {audio}"
    if i_video is not None:
        desc += f", interlaced video {i_video}, audio {i_audio}"
    return bytes(b), desc + "); VSDB and DTD offset grown, padding shortened, checksum fixed"


def cta_dtd_offset(b, offset):
    """Moves the first CTA block's DTD offset (byte 2) so it cuts through a data block."""
    b = bytearray(b)
    old = b[BLOCK + 2]
    b[BLOCK + 2] = offset
    cta = bytearray(b[BLOCK:2 * BLOCK])
    _fix(cta)
    b[BLOCK:2 * BLOCK] = cta
    return bytes(b), f"CTA DTD offset moved from {old} to {offset}, inside a data block; checksum fixed"


def keep_bytes(b, n):
    """Keeps only the first n bytes."""
    return bytes(b[:n]), f"only the first {n} of {len(b)} bytes kept"


def header_byte(b, index, value):
    """Changes one byte of the 8-byte EDID header."""
    b = bytearray(b)
    old = b[index]
    b[index] = value
    base = bytearray(b[:BLOCK])
    _fix(base)
    b[:BLOCK] = base
    return bytes(b), f"header byte {index} changed from 0x{old:02x} to 0x{value:02x}; checksum fixed"


OPS = {"hdmi_latency": hdmi_latency, "cta_dtd_offset": cta_dtd_offset,
       "keep_bytes": keep_bytes, "header_byte": header_byte}


def apply(b, transform):
    t = dict(transform)
    return OPS[t.pop("op")](b, **t)
