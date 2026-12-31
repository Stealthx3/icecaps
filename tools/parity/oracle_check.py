#!/usr/bin/env python3
# SPDX-License-Identifier: LGPL-2.1-or-later
"""oracle_check.py — compares parity/expected/ with what edid-decode prints for each vector.
Run through tools/parity/oracle-check.sh (lab guest). Python 3 stdlib only.

edid-decode is the reference tool of the Linux display community; it is the second opinion on the
expected answers, which tools/parity/edid_facts.py derives from the specifications. Only fields
edid-decode prints are compared; the sink key and the raw bytes are not its business.
"""
import json
import re
import subprocess
import sys

FORMATS = {  # edid-decode's names for CTA-861 audio format codes
    "Linear PCM": 1, "AC-3": 2, "MPEG 1 (Layers 1 & 2)": 3, "MPEG 1 Layer 3 (MP3)": 4,
    "MPEG2 (multichannel)": 5, "AAC LC": 6, "DTS": 7, "ATRAC": 8, "One Bit Audio": 9,
    "Enhanced AC-3 (DD+)": 10, "DTS-HD": 11, "MAT (MLP)": 12, "DST": 13, "WMA Pro": 14,
}


def decode(path):
    out = subprocess.run(["edid-decode", "--skip-hex-dump", path], capture_output=True, text=True)
    o = {"blocks": [], "sads": [], "hdmi": None, "hf": None}
    block = section = None
    sad = None
    for line in out.stdout.splitlines():
        s = line.strip()
        indent = len(line) - len(line.lstrip(" "))
        m = re.match(r"Block (\d+), (.*):$", line)
        if m:
            block = {"index": int(m.group(1)), "kind": m.group(2), "checksum_ok": True,
                     "basic_audio": False, "revision": None}
            o["blocks"].append(block)
            section = None
            continue
        if block is None:
            continue
        if line.startswith("Checksum:"):
            block["checksum_ok"] = "should be" not in line
            continue
        if indent == 2 and s.endswith(":"):
            section = s[:-1]
            sad = None
            continue
        if indent == 2:
            section = None
        if block["kind"] == "Base EDID":
            if s.startswith("EDID Structure Version & Revision:"):
                o["edid_version"] = s.split(":", 1)[1].strip()
            elif s.startswith("Manufacturer:"):
                o["manufacturer_pnp"] = s.split(":", 1)[1].strip()
            elif s.startswith("Model:"):
                o["product_code"] = int(s.split(":", 1)[1])
            elif s.startswith("Display Product Name:"):
                o["name"] = re.match(r"Display Product Name: '(.*)'", s).group(1).rstrip(" ")
            elif s.startswith("Extension blocks:"):
                o["extension_count"] = int(s.split(":", 1)[1])
        if block["kind"].startswith("CTA-861"):
            if s.startswith("Revision:") and indent == 2:
                block["revision"] = int(s.split(":", 1)[1])
            elif s == "Basic audio support":
                block["basic_audio"] = True
            elif section == "Audio Data Block":
                if indent == 4 and s.endswith(":"):
                    sad = {"format": FORMATS.get(s[:-1]), "name": s[:-1], "rates": [], "depths": [], "kbps": None}
                    o["sads"].append(sad)
                elif sad is not None and s.startswith("Max channels:"):
                    sad["channels"] = int(s.split(":", 1)[1])
                elif sad is not None and s.startswith("Supported sample rates (kHz):"):
                    sad["rates"] = sorted(round(float(x) * 1000) for x in s.split(":", 1)[1].split())
                elif sad is not None and s.startswith("Supported sample sizes (bits):"):
                    sad["depths"] = sorted(int(x) for x in s.split(":", 1)[1].split())
                elif sad is not None and s.startswith("Maximum bit rate:"):
                    sad["kbps"] = int(re.search(r"(\d+) kb/s", s).group(1))
            elif section == "Speaker Allocation Data Block":
                o["speakers_lines"] = o.get("speakers_lines", 0) + 1
            elif section and section.startswith("Vendor-Specific Data Block (HDMI), OUI 00-0C-03"):
                h = o["hdmi"] = o["hdmi"] or {"supports_ai": False, "max_tmds_mhz": None,
                                               "video_latency": None, "audio_latency": None}
                if s.startswith("Source physical address:"):
                    a = [int(x, 16) for x in s.split(":", 1)[1].strip().split(".")]
                    h["physical_address"] = f"0x{(a[0] << 12) | (a[1] << 8) | (a[2] << 4) | a[3]:04x}"
                elif s == "Supports_AI":
                    h["supports_ai"] = True
                elif s.startswith("Maximum TMDS clock:"):
                    h["max_tmds_mhz"] = int(re.search(r"(\d+) MHz", s).group(1))
                elif re.match(r"(Video|Audio) latency:", s):
                    which = "video_latency" if s.startswith("Video") else "audio_latency"
                    ms = re.search(r"(\d+) ms", s)
                    if ms:
                        h[which] = {"ms": int(ms.group(1))}
                    elif "not supported" in s:
                        h[which] = "not_supported"
                    else:                                  # "Unknown": raw 0, not given
                        h[which] = None
            elif section and section.startswith("Vendor-Specific Data Block (HDMI Forum), OUI C4-5D-D8"):
                f = o["hf"] = o["hf"] or {"scdc": False, "max_frl_rate": 0}
                if s.startswith("Version:"):
                    f["version"] = int(s.split(":", 1)[1])
                elif s.startswith("Maximum TMDS Character Rate:"):
                    f["max_tmds_mhz"] = int(re.search(r"(\d+) MHz", s).group(1))
                elif s == "SCDC Present":
                    f["scdc"] = True
                elif s.startswith("Max Fixed Rate Link:"):
                    f["frl_text"] = s
    return o


def invalid_latencies(path):
    """The latency fields whose raw value edid-decode's conformity check calls invalid. It prints a
    number for them all the same (raw 252 -> 505 ms), so the printed number alone isn't its answer."""
    out = subprocess.run(["edid-decode", "--check", "--skip-hex-dump", path], capture_output=True, text=True)
    return {f"{w.lower()}_latency" for w in re.findall(r"Invalid (Video|Audio) latency value \d+", out.stdout)}


def compare(name, exp, got):
    bad = []

    def chk(field, want, have):
        if want != have:
            bad.append(f"{name}: {field}: expected {want!r}, edid-decode {have!r}")

    idn, st = exp["identity"], exp["structure"]
    chk("edid_version", idn["edid_version"], got.get("edid_version"))
    if idn["manufacturer_pnp"] is not None:
        chk("manufacturer_pnp", idn["manufacturer_pnp"], got.get("manufacturer_pnp"))
    chk("product_code", idn["product_code"], got.get("product_code"))
    chk("name", idn["name"], got.get("name"))
    # edid-decode prints "Extension blocks: N" only when N > 0.
    chk("extension_count", st["extension_count"], got.get("extension_count", 0))
    chk("base_checksum_ok", st["base_checksum_ok"], got["blocks"][0]["checksum_ok"])
    ctas = [b for b in got["blocks"] if b["kind"].startswith("CTA-861")]
    chk("cta block count", len(st["cta_blocks"]), len(ctas))
    for c, b in zip(st["cta_blocks"], ctas):
        chk(f"cta[{c['block']}].revision", c["revision"], b["revision"])
        chk(f"cta[{c['block']}].checksum_ok", c["checksum_ok"], b["checksum_ok"])
        chk(f"cta[{c['block']}].basic_audio", c["basic_audio"], b["basic_audio"])
    sads = exp["audio"]["sads"]
    chk("sad count", len(sads), len(got["sads"]))
    for i, (e, g) in enumerate(zip(sads, got["sads"])):
        if g["format"] is not None:
            chk(f"sad[{i}].format_code", e["format_code"], g["format"])
        chk(f"sad[{i}].channels", e["channels"], g.get("channels"))
        chk(f"sad[{i}].rates_hz", e["rates_hz"], g["rates"])
        if e["format_code"] == 1:
            chk(f"sad[{i}].lpcm_bit_depths", e["lpcm_bit_depths"], g["depths"])
        if e["max_bitrate_kbps"] is not None or g["kbps"] is not None:
            chk(f"sad[{i}].max_bitrate_kbps", e["max_bitrate_kbps"], g["kbps"])
    spk = exp["audio"]["speaker_allocation"]
    if spk is not None:
        b = bytes.fromhex(spk)
        # edid-decode prints one line per speaker bit set (CTA-861-H table 34).
        chk("speaker count", sum(bin(x).count("1") for x in b), got.get("speakers_lines"))
    else:
        chk("speaker allocation present", False, "speakers_lines" in got)
    eh, gh = exp["hdmi"], got["hdmi"]
    chk("hdmi present", eh is not None, gh is not None)
    if eh and gh:
        for k in ("physical_address", "supports_ai", "max_tmds_mhz", "video_latency", "audio_latency"):
            chk(f"hdmi.{k}", eh[k], gh.get(k))
    ef, gf = exp["hdmi_forum"], got["hf"]
    chk("hdmi_forum present", ef is not None, gf is not None)
    if ef and gf:
        for k in ("version", "max_tmds_mhz", "scdc"):
            chk(f"hdmi_forum.{k}", ef[k], gf.get(k))
        frl_none = "frl_text" not in gf or "Not Supported" in gf["frl_text"]
        chk("hdmi_forum.max_frl_rate == 0", ef["max_frl_rate"] == 0, frl_none)
    return bad


def accepted():
    out = {}
    for line in open("tools/parity/oracle-accepted.tsv"):
        if line.startswith("#") or not line.strip():
            continue
        vector, field, reason = line.rstrip("\n").split("\t", 2)
        out[(vector, field)] = reason
    return out


def main():
    manifest = json.load(open("parity/manifest.json"))
    ok = accepted()
    problems, seen, checked = [], set(), 0
    for v in manifest["vectors"]:
        exp = json.load(open("parity/" + v["expected"]))
        if exp["result"] != "ok":
            continue
        got = decode("parity/" + v["edid"])
        if got["hdmi"]:
            for field in invalid_latencies("parity/" + v["edid"]):
                got["hdmi"][field] = None                  # invalid: it gives no latency
        for p in compare(v["name"], exp, got):
            key = (v["name"], p.split(": ")[1])
            if key in ok:
                seen.add(key)
                print(f"oracle-check: accepted {p} ({ok[key]})")
            else:
                problems.append(p)
        checked += 1
    stale = sorted(set(ok) - seen)
    for p in problems:
        print("oracle-check: " + p)
    for v, f in stale:
        print(f"oracle-check: stale accepted difference {v} {f}: remove it from oracle-accepted.tsv")
    print(f"oracle-check: {checked} vectors against edid-decode, {len(seen)} accepted, "
          f"{len(problems)} mismatches, {len(stale)} stale")
    return 1 if problems or stale else 0


if __name__ == "__main__":
    sys.exit(main())
