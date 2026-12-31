// SPDX-License-Identifier: LGPL-2.1-or-later
//! The cross-checks over a machine that has everything, changed in up to 24 places. Raw JSON mutations
//! mostly break the syntax; these edits keep it valid and reach the rules. Every single change is
//! tried by an ordinary test (`crates/icecaps-rules/tests/every_edit.rs`); this looks for bad
//! combinations. Input: three bytes per edit, which value (two bytes) and what it becomes.
#![no_main]

#[path = "../../crates/icecaps-rules/tests/support/check.rs"]
mod check;
#[path = "../../crates/icecaps-rules/tests/support/machine.rs"]
mod machine;

use icecaps_rules::Parts;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let m = machine::machine();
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
