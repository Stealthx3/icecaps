// SPDX-License-Identifier: LGPL-2.1-or-later
//! A machine that has everything (`machine.json`: two same-model TVs, a monitor and a panel, HDMI,
//! analog and Bluetooth audio, latencies, a CEC adapter, pads), every place in it that can be changed,
//! and what a change can put there. Used by `every_edit.rs` and by `fuzz/fuzz_targets/rules_edit.rs`.

use std::sync::OnceLock;

use serde_json::{Value, json};

/// The template, the path of every value in it, and what an edit can put there.
pub struct Machine {
    pub doc: Value,
    pub paths: Vec<String>,
    pub values: Vec<Value>,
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

pub fn machine() -> &'static Machine {
    static M: OnceLock<Machine> = OnceLock::new();
    M.get_or_init(|| {
        let doc: Value =
            serde_json::from_str(include_str!("machine.json")).expect("the template");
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
