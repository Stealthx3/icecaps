// SPDX-License-Identifier: LGPL-2.1-or-later
//! The same EDID bytes in AudioCaps' and DisplayCaps' parsers must give the same facts, or the same
//! refusal. Each library fuzzes its own parser against crashes; only IceCaps has both, and its
//! same-device check rests on them agreeing. The facts are those of the parity vectors
//! (`crates/icecaps-parity/src/facts.rs`), without the sink key, which AudioCaps has no public
//! function for. Each input runs as it is, and again with the header and checksums repaired, since
//! arbitrary bytes are refused at the header.
#![no_main]

#[macro_use]
#[path = "../../crates/icecaps-parity/src/facts.rs"]
mod facts;

use libfuzzer_sys::fuzz_target;
use serde_json::Value;

/// Read by `facts.rs`.
pub(crate) const SCHEMA: &str = "icecaps-parity-edid-facts-v1";

const BLOCK: usize = 128;

fn audiocaps(raw: &[u8]) -> Value {
    use audiocaps_parse::edid::{EdidError, parse_edid};
    let e = match parse_edid(raw) {
        Ok(e) => e,
        Err(EdidError::Empty) => return facts::error("fuzz", "empty"),
        Err(EdidError::TooShort(_)) => return facts::error("fuzz", "too_short"),
        Err(EdidError::BadHeader) => return facts::error("fuzz", "bad_header"),
    };
    let mut tags: Vec<u8> = vec![0x02; e.cta.len()];
    tags.extend(&e.other_extensions);
    edid_facts!("fuzz", raw, e, audiocaps_parse::edid::Latency, tags, Value::Null)
}

fn displaycaps(raw: &[u8]) -> Value {
    use displaycaps_parse::edid::{EdidError, parse_edid};
    let e = match parse_edid(raw) {
        Ok(e) => e,
        Err(EdidError::Empty) => return facts::error("fuzz", "empty"),
        Err(EdidError::TooShort(_)) => return facts::error("fuzz", "too_short"),
        Err(EdidError::BadHeader) => return facts::error("fuzz", "bad_header"),
    };
    let mut tags: Vec<u8> = vec![0x02; e.cta.len()];
    tags.extend(std::iter::repeat_n(0x70, e.displayid.len()));
    tags.extend(&e.other_extensions);
    edid_facts!("fuzz", raw, e, displaycaps_parse::edid::Latency, tags, Value::Null)
}

/// The first place where two documents differ, so a failure says what, not only that.
fn first_difference(a: &Value, d: &Value, at: &str) -> Option<String> {
    match (a, d) {
        (Value::Object(x), Value::Object(y)) if x.len() == y.len() => x
            .iter()
            .find_map(|(k, v)| first_difference(v, y.get(k).unwrap_or(&Value::Null), &format!("{at}/{k}"))),
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => x
            .iter()
            .zip(y)
            .enumerate()
            .find_map(|(i, (v, w))| first_difference(v, w, &format!("{at}/{i}"))),
        _ if a == d => None,
        _ => Some(format!("{at}: AudioCaps {a}, DisplayCaps {d}")),
    }
}

fn same(raw: &[u8]) {
    if let Some(what) = first_difference(&audiocaps(raw), &displaycaps(raw), "") {
        panic!("the parsers disagree at {what}");
    }
}

fn repaired(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < BLOCK {
        return None;
    }
    let mut b = data.to_vec();
    b[..8].copy_from_slice(&[0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0]);
    for blk in b.chunks_exact_mut(BLOCK) {
        let sum = blk[..BLOCK - 1].iter().fold(0u8, |a, x| a.wrapping_add(*x));
        blk[BLOCK - 1] = sum.wrapping_neg();
    }
    Some(b)
}

fuzz_target!(|data: &[u8]| {
    same(data);
    if let Some(b) = repaired(data) {
        same(&b);
    }
});
