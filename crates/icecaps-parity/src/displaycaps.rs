// SPDX-License-Identifier: LGPL-2.1-or-later
//! DisplayCaps 1.0.0's answers: `displaycaps_parse::edid::parse_edid`, and the sink key from
//! `displaycaps_model::sink_key` over the parsed identity and `displaycaps_parse::edid::serial`,
//! as DisplayCaps' own snapshot derives it.

use displaycaps_parse::edid::{EdidError, parse_edid, serial};
use serde_json::Value;

/// The facts DisplayCaps reports for one vector.
pub fn facts(name: &str, raw: &[u8]) -> Value {
    let e = match parse_edid(raw) {
        Ok(e) => e,
        Err(EdidError::Empty) => return crate::facts::error(name, "empty"),
        Err(EdidError::TooShort(_)) => return crate::facts::error(name, "too_short"),
        Err(EdidError::BadHeader) => return crate::facts::error(name, "bad_header"),
    };
    let key = displaycaps_model::sink_key(
        e.manufacturer.as_deref(),
        e.manufacturer_id.swap_bytes(),
        e.product_code,
        serial(raw).as_deref(),
    );
    // DisplayCaps sorts extension blocks into CTA, DisplayID (0x70) and the rest.
    let mut tags: Vec<u8> = vec![0x02; e.cta.len()];
    tags.extend(std::iter::repeat_n(0x70, e.displayid.len()));
    tags.extend(&e.other_extensions);
    edid_facts!(name, raw, e, displaycaps_parse::edid::Latency, tags, key)
}
