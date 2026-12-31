// SPDX-License-Identifier: LGPL-2.1-or-later
//! Every single change to a machine that has everything: each value in the three documents replaced
//! by each value of a list (wrong types, extreme numbers, empty things, every string of the
//! documents). No change may panic, overflow or break what holds for all links (`support/check.rs`).

#[path = "support/check.rs"]
mod check;
#[path = "support/machine.rs"]
mod machine;

use std::panic::{AssertUnwindSafe, catch_unwind};

use icecaps_rules::{Parts, links};
use serde_json::Value;

fn parts(doc: &Value) -> Parts<'_> {
    let part = |k: &str| doc.get(k).filter(|v| !v.is_null());
    Parts {
        audio: part("audio"),
        display: part("display"),
        input: part("input"),
    }
}

/// The machine reaches every kind of link, so changing it means something.
#[test]
fn the_machine_has_every_kind_of_link() {
    let m = machine::machine();
    let out = links(&parts(&m.doc));
    let has = |kind: &str, confidence: &str| {
        out.iter()
            .any(|l| l["kind"] == kind && l["confidence"] == confidence)
    };
    for (kind, confidence) in [
        ("same_device", "matched"),
        ("same_device", "likely"),
        ("same_device", "unknown"),
        ("av_sync", "matched"),
        ("audio_follows_picture", "unknown"),
    ] {
        assert!(has(kind, confidence), "{kind} {confidence}: {out:?}");
    }
    assert!(out.iter().any(|l| l["kind"] == "setup"));
    assert_eq!(
        out,
        links(&parts(&m.doc)),
        "the same documents, the same links"
    );
}

#[test]
fn no_single_change_breaks_the_rules() {
    let m = machine::machine();
    let mut bad = Vec::new();
    let mut tried = 0;
    for at in &m.paths {
        for v in &m.values {
            let mut doc = m.doc.clone();
            *doc.pointer_mut(at).expect("a place in the machine") = v.clone();
            tried += 1;
            if catch_unwind(AssertUnwindSafe(|| check::check(&parts(&doc)))).is_err() {
                bad.push(format!("{at} = {v}"));
            }
        }
    }
    println!("{tried} changes tried");
    assert!(tried > 20_000);
    assert!(bad.is_empty(), "{} of {tried}: {bad:#?}", bad.len());
}
