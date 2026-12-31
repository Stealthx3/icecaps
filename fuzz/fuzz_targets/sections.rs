// SPDX-License-Identifier: LGPL-2.1-or-later
//! The scope and options JSON an app passes to `icecaps_probe`: any text splits into sections or is
//! refused with a message, and CEC stays on in at most one library, with nothing else changed.
#![no_main]

use icecaps_rules::sections::{PARTS, Section, keep_one_cec, split};
use libfuzzer_sys::fuzz_target;
use serde_json::Value;

fn doc(s: &Section) -> Value {
    match s {
        Some(Some(j)) => serde_json::from_str(j).expect("a section is JSON"),
        _ => Value::Null,
    }
}

fn cec_on(v: &Value) -> bool {
    v.get("cec") == Some(&Value::Bool(true))
}

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let mut opts = match split("options", Some(text)) {
        Ok(s) => s,
        Err(e) => {
            assert!(e.starts_with("options: "), "an error names its argument: {e}");
            return;
        }
    };
    for s in opts.iter().flatten().flatten() {
        assert!(!s.contains('\0'), "a section can become a C string");
    }
    let before = opts.clone();
    let cec = keep_one_cec(&mut opts);
    let asked: Vec<usize> = (0..3).filter(|&i| cec_on(&doc(&before[i]))).collect();
    let on: Vec<usize> = (0..3).filter(|&i| cec_on(&doc(&opts[i]))).collect();
    assert_eq!(on.len(), asked.len().min(1), "CEC in one library when asked for");
    assert_eq!(
        cec["library"],
        on.first().map_or(Value::Null, |&i| Value::from(PARTS[i]))
    );
    let off: Vec<Value> = asked
        .iter()
        .filter(|i| !on.contains(i))
        .map(|&i| Value::from(PARTS[i]))
        .collect();
    assert_eq!(cec["turned_off"], Value::from(off));
    for i in 0..3 {
        let (mut b, mut a) = (doc(&before[i]), doc(&opts[i]));
        assert_eq!(before[i].is_none(), opts[i].is_none());
        for v in [&mut b, &mut a] {
            if let Some(m) = v.as_object_mut() {
                m.remove("cec");
            }
        }
        assert_eq!(a, b, "only `cec` may change");
    }
});
