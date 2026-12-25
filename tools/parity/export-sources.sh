#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# export-sources.sh — copies every source file named in tools/parity/sources.json out of the local
# AudioCaps, DisplayCaps and icesuite-lab checkouts at their pinned commits, with `git show` only
# (no checkout, nothing in those repositories changes), into build/parity-src/. Runs on the host,
# where the sibling checkouts are; tools/parity/build.py then runs in the lab guest.
# Usage: tools/parity/export-sources.sh [<dir holding the checkouts>]   (default: the parent folder)
set -euo pipefail
cd "$(dirname "$0")/../.."
ROOT="${1:-..}"
OUT=build/parity-src
rm -rf "$OUT"; mkdir -p "$OUT"
python3 -I - "$ROOT" "$OUT" <<'PY'
import json, os, subprocess, sys
root, out = sys.argv[1:]
src = json.load(open("tools/parity/sources.json"))
for v in src["vectors"]:
    repo = src["repos"][v["repo"]]
    checkout = os.path.join(root, v["repo"])
    have = subprocess.run(["git", "-C", checkout, "rev-parse", f"{repo['commit']}^{{commit}}"],
                          capture_output=True, text=True)
    if have.returncode != 0:
        sys.exit(f"export: {v['repo']} has no commit {repo['commit']}")
    if repo.get("tag"):
        tag = subprocess.run(["git", "-C", checkout, "rev-parse", f"{repo['tag']}^{{commit}}"],
                             capture_output=True, text=True).stdout.strip()
        if tag != repo["commit"]:
            sys.exit(f"export: {v['repo']} tag {repo['tag']} is {tag}, not {repo['commit']}")
    data = subprocess.run(["git", "-C", checkout, "show", f"{repo['commit']}:{v['path']}"],
                          capture_output=True, check=True).stdout
    open(os.path.join(out, v["name"] + ".src"), "wb").write(data)
    print(f"export: {v['name']:24} {len(data):6} bytes  {v['repo']}@{repo['commit'][:7]}")
PY
