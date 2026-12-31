// SPDX-License-Identifier: LGPL-2.1-or-later
//! The cross-checks over any three JSON documents, separated by NUL bytes: audio, display, input. A
//! part that isn't JSON counts as left out.
#![no_main]

#[path = "../../crates/icecaps-rules/tests/support/check.rs"]
mod check;

use icecaps_rules::Parts;
use libfuzzer_sys::fuzz_target;
use serde_json::Value;

fuzz_target!(|data: &[u8]| {
    let mut parts = data
        .splitn(3, |b| *b == 0)
        .map(|p| serde_json::from_slice::<Value>(p).ok());
    let mut next = || parts.next().flatten();
    let (audio, display, input) = (next(), next(), next());
    check::check(&Parts {
        audio: audio.as_ref(),
        display: display.as_ref(),
        input: input.as_ref(),
    });
});
