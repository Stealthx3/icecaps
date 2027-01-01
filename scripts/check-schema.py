#!/usr/bin/env python3
# SPDX-License-Identifier: LGPL-2.1-or-later
"""The combined snapshot against its schema, in two forms.

The published schema is open: until 2.0 a later version may add fields, kinds of link and states, and
an app that checks with the 1.0 schema must not refuse them. Ours is strict: made here from the
published one, with every object closed and the values of 1.0 only, so that a mistyped name is noticed.

- Every snapshot given passes both.
- With one addition at each level, and with all of them, it passes the published schema and fails the strict one.
- With one known field of a wrong type, or missing, it fails the published schema.

Usage: python3 scripts/check-schema.py SNAPSHOT.json...   (needs python3-jsonschema)
"""
import copy
import json
import pathlib
import sys

from jsonschema import Draft202012Validator

SCHEMA = pathlib.Path(__file__).parent.parent / "schema/icecaps-snapshot-v1.schema.json"
PARTS = ["audio", "display", "input"]
KINDS = ["same_device", "av_sync", "audio_follows_picture", "setup"]
STATES = ["known", "estimated", "unknown", "to_display", "other_device", "elsewhere"]
SETUPS = ["deck_handheld", "deck_docked", "living_room", "desk", None]


def strict(schema):
    s = copy.deepcopy(schema)

    def close(node):
        if isinstance(node, dict):
            if isinstance(node.get("properties"), dict):
                node["additionalProperties"] = False
            for v in node.values():
                close(v)

    close(s)
    cec, link = s["properties"]["cec"]["properties"], s["properties"]["links"]["items"]["properties"]
    cec["library"]["enum"] = PARTS + [None]
    cec["turned_off"]["items"]["enum"] = PARTS
    link["kind"]["enum"] = KINDS
    link["members"]["items"]["properties"]["part"]["enum"] = PARTS
    link["result"]["properties"]["state"]["enum"] = STATES
    link["result"]["properties"]["name"]["enum"] = SETUPS
    return s


def links(doc, kind):
    return next(x for x in doc["links"] if x["kind"] == kind)


def member(doc):
    return next(x for x in doc["links"] if x.get("members"))["members"][0]


def put(get, key, value):
    def change(doc):
        get(doc)[key] = value
    return change


NEW = {"since": "1.1"}
ADDITIONS = {
    "a field at the top": put(lambda d: d, "failures", [{"part": "display", "error": "made up"}]),
    "a fourth library": put(lambda d: d["libraries"], "madeupcaps", {"version": "1.0.0", "abi": 1, "schema": "1"}),
    "a field of a library": put(lambda d: d["libraries"]["audiocaps"], "commit", "made up"),
    "a field of cec": put(lambda d: d["cec"], "reason", "made up"),
    "a field of a link": put(lambda d: d["links"][0], "detail", NEW),
    "a field of a member": put(member, "name", "made up"),
    "a field of a result": put(lambda d: links(d, "setup")["result"], "detail", NEW),
    "a kind of link": lambda d: d["links"].append({"kind": "made_up", "confidence": "likely", "members": [], "evidence": []}),
    "a state": put(lambda d: links(d, "audio_follows_picture")["result"], "state", "made_up"),
    "a setup": put(lambda d: links(d, "setup")["result"], "name", "made_up"),
}
WRONG = {
    "schema": put(lambda d: d, "schema", "icecaps-snapshot-v2"),
    "icecaps": put(lambda d: d, "icecaps", 1),
    "generation": put(lambda d: d, "generation", "1"),
    "a library's abi": put(lambda d: d["libraries"]["audiocaps"], "abi", "1"),
    "cec.library": put(lambda d: d["cec"], "library", 1),
    "cec.turned_off": put(lambda d: d["cec"], "turned_off", "audio"),
    "audio": put(lambda d: d, "audio", []),
    "links": put(lambda d: d, "links", {}),
    "kind": put(lambda d: d["links"][0], "kind", 1),
    "confidence": put(lambda d: d["links"][0], "confidence", "certain"),
    "a member's part": put(member, "part", 1),
    "a member's id": put(member, "id", 1),
    "evidence": put(lambda d: d["links"][0], "evidence", "text"),
    "result": put(lambda d: links(d, "setup"), "result", "desk"),
    "state": put(lambda d: links(d, "audio_follows_picture")["result"], "state", 1),
    "name": put(lambda d: links(d, "setup")["result"], "name", 1),
    "links missing": lambda d: d.pop("links"),
    "kind missing": lambda d: d["links"][0].pop("kind"),
}


def main(paths):
    schema = json.loads(SCHEMA.read_text())
    Draft202012Validator.check_schema(schema)
    public, ours = Draft202012Validator(schema), Draft202012Validator(strict(schema))
    bad = []
    additions = wrong = delays = 0
    for path in paths:
        doc = json.loads(pathlib.Path(path).read_text())
        for name, v in (("published", public), ("strict", ours)):
            bad += [f"{path}: {name}: {e.json_path}: {e.message[:200]}" for e in v.iter_errors(doc)]
        kinds = {x["kind"] for x in doc["links"]}
        if not {"audio_follows_picture", "setup"} <= kinds or not any(x.get("members") for x in doc["links"]):
            continue  # a part is missing in this one; the made-up versions need all levels
        newer = copy.deepcopy(doc)
        for what, change in ADDITIONS.items():
            one = copy.deepcopy(doc)
            change(one)
            change(newer)
            additions += 1
            if not public.is_valid(one):
                bad.append(f"{path}: the published schema refuses {what}")
            if ours.is_valid(one):
                bad.append(f"{path}: the strict schema doesn't notice {what}")
        if not public.is_valid(newer):
            bad.append(f"{path}: the published schema refuses all additions together")
        cases = dict(WRONG)
        if "av_sync" in kinds:
            delays += 1
            cases["audio_delay_ms"] = put(lambda d: links(d, "av_sync")["result"], "audio_delay_ms", "20")
        for what, change in cases.items():
            one = copy.deepcopy(doc)
            change(one)
            wrong += 1
            if public.is_valid(one):
                bad.append(f"{path}: the published schema doesn't notice a wrong {what}")
    print("\n".join(bad) or f"schema: {len(paths)} snapshots, {additions} additions let in, {wrong} faults noticed")
    if not (additions and wrong and delays):
        bad.append("no snapshot had every level")
        print(bad[-1])
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
