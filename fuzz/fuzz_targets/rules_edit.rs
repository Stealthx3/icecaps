// SPDX-License-Identifier: LGPL-2.1-or-later
//! The cross-checks over a machine that has everything (`templates/machine.json`: two same-model
//! TVs and a monitor, HDMI, analog and Bluetooth audio, latencies, a CEC adapter, pads), changed in a
//! few places. Raw JSON mutations mostly break the syntax; these edits keep it valid and reach the
//! rules. Input: three bytes per edit, which value (two bytes) and what it becomes.
#![no_main]

#[path = "check.rs"]
mod check;

use std::sync::OnceLock;

use icecaps_rules::Parts;
use libfuzzer_sys::fuzz_target;
use serde_json::{Value, json};

/// The template, the path of every value in it, and what an edit can put there.
struct Machine {
    doc: Value,
    paths: Vec<String>,
    values: Vec<Value>,
}

fn walk(v: &Value, at: String, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                walk(x, format!("{at}/{k}"), out);
            }
        }
        Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                walk(x, format!("{at}/{i}"), out);
            }
        }
        _ => {}
    }
    out.push(at);
}

fn machine() -> &'static Machine {
    static M: OnceLock<Machine> = OnceLock::new();
    M.get_or_init(|| {
        let doc: Value =
            serde_json::from_str(include_str!("../templates/machine.json")).expect("the template");
        let mut paths = Vec::new();
        for part in ["audio", "display", "input"] {
            walk(&doc[part], format!("/{part}"), &mut paths);
        }
        let mut values = vec![
            json!(null),
            json!(true),
            json!(false),
            json!(0),
            json!(-1),
            json!(1),
            json!(65535),
            json!(65536),
            json!(i64::MAX),
            json!(i64::MIN),
            json!(u64::MAX),
            json!(1.5e300),
            json!(""),
            json!("-"),
            json!("redacted"),
            json!([]),
            json!({}),
            json!({ "state": "unknown" }),
            json!({ "state": "known" }),
            json!({ "state": "known", "value": null }),
        ];
        // Every string in the template too, so keys, ids and states meet in new places.
        for p in &paths {
            if let Some(Value::String(s)) = doc.pointer(p)
                && !values.iter().any(|v| v == s)
            {
                values.push(Value::from(s.clone()));
            }
        }
        Machine { doc, paths, values }
    })
}

fuzz_target!(|data: &[u8]| {
    let m = machine();
    let mut doc = m.doc.clone();
    for e in data.chunks_exact(3).take(24) {
        let at = &m.paths[usize::from(u16::from_le_bytes([e[0], e[1]])) % m.paths.len()];
        // An earlier edit may have removed the place.
        if let Some(v) = doc.pointer_mut(at) {
            *v = m.values[usize::from(e[2]) % m.values.len()].clone();
        }
    }
    let part = |k: &str| doc.get(k).filter(|v| !v.is_null());
    check::check(&Parts {
        audio: part("audio"),
        display: part("display"),
        input: part("input"),
    });
});
