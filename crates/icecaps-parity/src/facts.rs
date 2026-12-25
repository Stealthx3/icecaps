// SPDX-License-Identifier: LGPL-2.1-or-later
//! Builds the facts document from a library's parsed EDID.
//!
//! AudioCaps' and DisplayCaps' `Edid` types are separate copies with the same field and method
//! names for everything the parity facts cover, so one macro reads either. Each library's own
//! methods decode the values (SAD rates, bit depths, latencies); this module only arranges them.

use serde_json::{Value, json};

/// `0x%04x`.
pub(crate) fn hex16(v: u16) -> String {
    format!("0x{v:04x}")
}

/// Facts for a parse error, by the error's name.
pub(crate) fn error(name: &str, result: &str) -> Value {
    json!({ "schema": crate::SCHEMA, "vector": name, "result": result })
}

/// Builds the facts of a parsed EDID. `$edid` is the library's `Edid`, `$lat` the path of its
/// `Latency` enum, `$tags` the extension-block tags in the order the library saw them, `$key` the
/// sink key as the library derives it.
macro_rules! edid_facts {
    ($name:expr, $raw:expr, $edid:expr, $lat:path, $tags:expr, $key:expr) => {{
        use $lat as Lat;
        let e = &$edid;
        let lat = |l: Option<Lat>| match l {
            None => serde_json::Value::Null,
            Some(Lat::NotSupported) => serde_json::json!("not_supported"),
            Some(Lat::Ms(ms)) => serde_json::json!({ "ms": ms }),
        };
        let mut tags: Vec<String> = $tags.iter().map(|t: &u8| format!("0x{t:02x}")).collect();
        tags.sort();
        let ctas: Vec<serde_json::Value> = e
            .cta
            .iter()
            .map(|c| {
                serde_json::json!({
                    "block": c.block,
                    "revision": c.revision,
                    "checksum_ok": c.checksum_ok,
                    "basic_audio": c.basic_audio,
                    "truncated": c.truncated,
                    "vendor_ouis": c.vendor_ouis.iter().map(|o| format!("0x{o:06x}")).collect::<Vec<_>>(),
                    "extended_tags": c.extended_tags,
                })
            })
            .collect();
        let sads: Vec<serde_json::Value> = e
            .sads()
            .map(|s| {
                serde_json::json!({
                    "raw": s.raw.iter().map(|b| format!("{b:02x}")).collect::<String>(),
                    "format_code": s.format_code(),
                    "channels": s.channels(),
                    "rates_hz": s.rates_hz(),
                    "lpcm_bit_depths": s.lpcm_bit_depths(),
                    "max_bitrate_kbps": s.max_bitrate_kbps(),
                })
            })
            .collect();
        let hdmi = e.hdmi().map(|h| {
            serde_json::json!({
                "physical_address": $crate::facts::hex16(h.physical_address),
                "supports_ai": h.supports_ai,
                "max_tmds_mhz": h.max_tmds_mhz,
                "video_latency": lat(h.video_latency_ms),
                "audio_latency": lat(h.audio_latency_ms),
            })
        });
        let hf = e.hdmi_forum().map(|f| {
            serde_json::json!({
                "version": f.version,
                "max_tmds_mhz": f.max_tmds_mhz,
                "scdc": f.scdc,
                "max_frl_rate": f.max_frl_rate,
            })
        });
        let raw: &[u8] = $raw;
        serde_json::json!({
            "schema": $crate::SCHEMA,
            "vector": $name,
            "result": "ok",
            "identity": {
                "edid_version": format!("{}.{}", e.version.0, e.version.1),
                "manufacturer_id": $crate::facts::hex16(e.manufacturer_id),
                "manufacturer_pnp": e.manufacturer,
                "product_code": e.product_code,
                "week": e.week,
                "year": e.year,
                "name": e.name,
                "sink_key": $key,
            },
            "structure": {
                "length": raw.len(),
                "extension_count": e.extension_count,
                "missing_extensions": e.missing_extensions,
                "base_checksum_ok": e.checksum_ok,
                "extension_tags": tags,
                "cta_blocks": ctas,
            },
            "audio": {
                "sads": sads,
                "speaker_allocation": e.speaker_allocation()
                    .map(|s| s.iter().map(|b| format!("{b:02x}")).collect::<String>()),
            },
            "hdmi": hdmi,
            "hdmi_forum": hf,
        })
    }};
}
