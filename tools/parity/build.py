#!/usr/bin/env python3
# SPDX-License-Identifier: LGPL-2.1-or-later
"""build.py — builds parity/ (the shared EDID vectors) from the files tools/parity/export-sources.sh
copied into build/parity-src/. Python 3 stdlib only; runs in the lab guest.

For each vector in tools/parity/sources.json it:
  1. takes the source bytes (or the hex in a JSON profile's field),
  2. replaces a real monitor's model name with the placeholder sources.json gives (owner's rule of
     12 Dec for goldens: model names become placeholders, the bytes the tests need stay) and fixes
     the base-block checksum,
  3. refuses a real device's EDID that still carries a serial (only synthetic-* vectors may carry
     their made-up serials),
  then makes the synthetic vectors from vectors already built (sources.json "synthetic",
  transforms in synth.py), each recording its base and transform in the manifest; where sources.json
  gives values under "expect" (written by hand from the standard), it stops if the decoder's answer is
  another one, so the decoder can't write its own mistake into the expected answers, and
  4. writes parity/edid/<name>.bin, parity/expected/<name>.json (tools/parity/edid_facts.py) and
     parity/manifest.json.

  build.py           write parity/
  build.py --check   rebuild in memory and fail if parity/ differs (CI and gate.sh)
"""
import hashlib
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import edid_facts  # noqa: E402
import synth  # noqa: E402

SET_ID = "icecaps-parity-edid"
SET_VERSION = "1.2"   # 1: committed fixtures only; 1.1: plus synthetic vectors (synth.py); 1.2: latency edges


def placeholder(b, text):
    b = bytearray(b)
    hit = False
    for off in edid_facts.DESCRIPTORS:
        d = b[off:off + 18]
        # The name descriptor (0xFC), and a dummy descriptor (0x10) that still holds a name's text.
        if d[0] == 0 and d[1] == 0 and (d[3] == 0xFC or (d[3] == 0x10 and any(d[5:18].strip(b" \n\0")))):
            b[off + 5:off + 18] = (text.encode("ascii") + b"\n" + b" " * 12)[:13]
            hit = True
    if not hit:
        sys.exit("build: placeholder asked for, but no name or text-holding dummy descriptor")
    b[127] = (256 - sum(b[:127]) % 256) % 256
    return bytes(b)


def serial_left(b):
    if len(b) < 128:
        return False
    return edid_facts.serial_for_key(b) is not None


def hold_to(v, expected):
    """Fails unless the decoder gives the values sources.json states for this vector."""
    for field, want in v.get("expect", {}).items():
        have = expected
        for k in field.split("."):
            have = have[k]
        if have != want:
            sys.exit(f"build: {v['name']}: {field} must be {want!r}, but edid_facts.py gives {have!r}")


def build(src_dir):
    src = json.load(open("tools/parity/sources.json"))
    files, manifest = {}, []
    for v in src["vectors"]:
        repo = src["repos"][v["repo"]]
        raw = open(os.path.join(src_dir, v["name"] + ".src"), "rb").read()
        orig = bytes.fromhex(json.loads(raw)[v["json_hex"]]) if v.get("json_hex") else raw
        data = orig
        transforms = []
        if v.get("placeholder_name"):
            data = placeholder(data, v["placeholder_name"])
            transforms.append(f"model name -> placeholder '{v['placeholder_name']}', base checksum fixed")
        if not v["name"].startswith("synthetic-") and serial_left(data):
            sys.exit(f"build: {v['name']} still carries a serial; redact it at the source first")
        expected = edid_facts.facts(data, v["name"])
        files[f"parity/edid/{v['name']}.bin"] = data
        files[f"parity/expected/{v['name']}.json"] = (json.dumps(expected, indent=2) + "\n").encode()
        manifest.append({
            "name": v["name"],
            "edid": f"edid/{v['name']}.bin",
            "expected": f"expected/{v['name']}.json",
            "sha256": hashlib.sha256(data).hexdigest(),
            "length": len(data),
            "result": expected["result"],
            "what": v["what"],
            "source": {"repo": v["repo"], "tag": repo.get("tag"), "commit": repo["commit"],
                       "path": v["path"] + (f" (field \"{v['json_hex']}\")" if v.get("json_hex") else ""),
                       "sha256": hashlib.sha256(orig).hexdigest()},
            "transforms": transforms,
        })
    built = {m["name"]: (files[f"parity/edid/{m['name']}.bin"], m) for m in manifest}
    for v in src.get("synthetic", []):
        if not v["name"].startswith("synthetic-"):
            sys.exit(f"build: synthetic vector {v['name']} must be named synthetic-*")
        base, bm = built[v["base"]]
        data, desc = synth.apply(base, v["transform"])
        expected = edid_facts.facts(data, v["name"])
        hold_to(v, expected)
        files[f"parity/edid/{v['name']}.bin"] = data
        files[f"parity/expected/{v['name']}.json"] = (json.dumps(expected, indent=2) + "\n").encode()
        manifest.append({
            "name": v["name"],
            "edid": f"edid/{v['name']}.bin",
            "expected": f"expected/{v['name']}.json",
            "sha256": hashlib.sha256(data).hexdigest(),
            "length": len(data),
            "result": expected["result"],
            "what": v["what"],
            "synthetic": True,
            "base": v["base"],
            "source": bm["source"],
            "transforms": bm["transforms"] + [f"from {v['base']}: {desc}"],
        })
    doc = {
        "set": SET_ID,
        "version": SET_VERSION,
        "schema": edid_facts.SCHEMA,
        "generator": "tools/parity/build.py",
        "vectors": manifest,
    }
    files["parity/manifest.json"] = (json.dumps(doc, indent=2) + "\n").encode()
    return files


def main(argv):
    check = "--check" in argv
    src_dir = "build/parity-src"
    if check and not os.path.isdir(src_dir):
        # Without the exported sources, check what can be checked: the expected answers against
        # the committed vectors and the manifest's hashes.
        doc = json.load(open("parity/manifest.json"))
        bad = 0
        for v in doc["vectors"]:
            data = open(os.path.join("parity", v["edid"]), "rb").read()
            want = (json.dumps(edid_facts.facts(data, v["name"]), indent=2) + "\n").encode()
            have = open(os.path.join("parity", v["expected"]), "rb").read()
            if hashlib.sha256(data).hexdigest() != v["sha256"] or want != have:
                print(f"build --check: {v['name']} differs", file=sys.stderr)
                bad += 1
        listed = {os.path.basename(v["edid"]) for v in doc["vectors"]}
        extra = set(os.listdir("parity/edid")) - listed
        for e in sorted(extra):
            print(f"build --check: parity/edid/{e} is not in the manifest", file=sys.stderr)
        print(f"build --check: {len(doc['vectors'])} vectors, {bad + len(extra)} problems")
        return 1 if bad or extra else 0
    files = build(src_dir)
    if check:
        bad = [p for p, b in files.items() if not os.path.exists(p) or open(p, "rb").read() != b]
        for p in bad:
            print(f"build --check: {p} differs", file=sys.stderr)
        print(f"build --check: {len(files)} files, {len(bad)} differ")
        return 1 if bad else 0
    os.makedirs("parity/edid", exist_ok=True)
    os.makedirs("parity/expected", exist_ok=True)
    for p, b in files.items():
        open(p, "wb").write(b)
    print(f"build: {len(files) - 1} files for {(len(files) - 1) // 2} vectors -> parity/")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
