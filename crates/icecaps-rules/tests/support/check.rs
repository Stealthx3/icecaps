// SPDX-License-Identifier: LGPL-2.1-or-later
//! What must hold for the links of any three documents, well-formed or not (shared by
//! `every_edit.rs` and the fuzz targets over the rules).

use icecaps_rules::{Parts, linked_display, links, paths};
use serde_json::Value;

const KINDS: [&str; 4] = ["same_device", "av_sync", "audio_follows_picture", "setup"];

fn ids<'a>(link: &'a Value, part: &str) -> Vec<&'a str> {
    link["members"]
        .as_array()
        .expect("members is a list")
        .iter()
        .filter(|m| m["part"] == part)
        .map(|m| m["id"].as_str().expect("a member has an id"))
        .collect()
}

pub fn check(p: &Parts) {
    let out = links(p);
    for l in &out {
        assert!(KINDS.iter().any(|k| l["kind"] == *k), "{l}");
        assert!(
            ["matched", "likely", "unknown"]
                .iter()
                .any(|c| l["confidence"] == *c),
            "{l}"
        );
        for m in l["members"].as_array().expect("members is a list") {
            assert!(
                ["audio", "display", "input"]
                    .iter()
                    .any(|k| m["part"] == *k),
                "{l}"
            );
            assert!(m["id"].is_string(), "{l}");
        }
        let ev = l["evidence"].as_array().expect("evidence is a list");
        assert!(!ev.is_empty(), "every link says why: {l}");
        assert!(
            ev.iter().all(|e| e.as_str().is_some_and(|s| !s.is_empty())),
            "{l}"
        );
    }
    let (Some(audio), Some(display)) = (p.audio, p.display) else {
        return;
    };
    // A key identifies a display only when exactly one connected display has it: a matched pair of
    // display and audio (no input member, so not a CEC link) needs such a key on that endpoint.
    let key = |e: &Value, at: &str| paths::known_str(e, at).map(str::to_string);
    let connected: Vec<&Value> = paths::list(display, paths::DC_ENDPOINTS)
        .iter()
        .filter(|d| paths::known_str(d, paths::DC_STATUS) == Some("connected"))
        .collect();
    for l in out
        .iter()
        .filter(|l| l["kind"] == "same_device" && l["confidence"] == "matched")
    {
        let (a, d) = (ids(l, "audio"), ids(l, "display"));
        if a.is_empty() || d.is_empty() || !ids(l, "input").is_empty() {
            continue;
        }
        let one = paths::list(audio, paths::AC_ENDPOINTS)
            .iter()
            .filter(|e| e.get("id").and_then(Value::as_str).unwrap_or_default() == a[0])
            .filter_map(|e| key(e, paths::AC_SINK_KEY))
            .any(|k| {
                connected
                    .iter()
                    .filter(|c| key(c, paths::DC_SINK_KEY).as_deref() == Some(&k))
                    .count()
                    == 1
            });
        assert!(one, "matched on a key that names no single display: {l}");
    }
    for e in paths::list(audio, paths::AC_ENDPOINTS) {
        let id = e.get("id").and_then(Value::as_str).unwrap_or_default();
        if let Some(d) = linked_display(p, id) {
            assert!(
                connected
                    .iter()
                    .any(|c| c.get("id").and_then(Value::as_str).unwrap_or_default() == d),
                "the linked display is a connected one"
            );
        }
    }
}
