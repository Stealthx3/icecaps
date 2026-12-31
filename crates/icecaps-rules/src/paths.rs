// SPDX-License-Identifier: LGPL-2.1-or-later
//! Every field the rules read, in one place: the libraries' snapshot JSON as their C ABI returns
//! it (AudioCaps 1.1.4, DisplayCaps 1.1.0, InputCaps 1.1.1). When a refinement pass
//! renames a field, this table is the one edit. A value wrapped as `{"state": "known", "value": …}`
//! is read through [`known`]; any other state counts as missing.

use std::collections::HashSet;
use std::sync::OnceLock;

use serde_json::Value;
use sha2::{Digest, Sha256};

/// AudioCaps: the endpoint list; per endpoint its id, class, direction and transport.
pub const AC_ENDPOINTS: &str = "/endpoints";
/// AudioCaps endpoint: `hdmi_dp`, `analog`, `usb`, `bluetooth`, … (wrapped).
pub const AC_TRANSPORT: &str = "/transport";
/// AudioCaps endpoint: `playback` or `capture`.
pub const AC_DIRECTION: &str = "/direction";
/// AudioCaps endpoint: the sink's key (wrapped), from the EDID.
pub const AC_SINK_KEY: &str = "/sink/identity/sink_key";
/// AudioCaps endpoint: how the sink's key was derived; says why when it names only the model.
pub const AC_SINK_KEY_FROM: &str = "/sink/identity/sink_key/provenance/source/from";
/// AudioCaps endpoint: the ELD's audio sync delay (wrapped, ms).
pub const AC_SYNC_DELAY: &str = "/sink/sync_delay_ms";
/// AudioCaps endpoint: devices behind the sink, read over CEC (wrapped list).
pub const AC_DOWNSTREAM: &str = "/sink/downstream";
/// AudioCaps endpoint: the HDMI/DP link (wrapped): connector, physical_address (number),
/// video_latency_ms, audio_latency_ms (absent when not given).
pub const AC_LINK: &str = "/sink/link";
/// AudioCaps endpoint: whether a sink is attached (wrapped bool).
pub const AC_SINK_PRESENT: &str = "/sink_presence/present";
/// AudioCaps: the sound servers; per server its `availability.state` and `default_sink` (wrapped id).
pub const AC_SERVERS: &str = "/servers";

/// DisplayCaps: the endpoint list; per endpoint its id (the DRM connector name) and class.
pub const DC_ENDPOINTS: &str = "/endpoints";
/// DisplayCaps endpoint: `connected` or `disconnected` (wrapped).
pub const DC_STATUS: &str = "/status";
/// DisplayCaps endpoint: connector type, `hdmi`, `display_port`, `edp`, … (wrapped).
pub const DC_CONNECTOR: &str = "/connector";
/// DisplayCaps endpoint: the sink's key (wrapped), from the EDID.
pub const DC_SINK_KEY: &str = "/sink/identity/sink_key";
/// DisplayCaps endpoint: EDID facts (wrapped): extensions, interface.
pub const DC_EDID: &str = "/sink/edid";
/// DisplayCaps endpoint: the modes (wrapped list; `preferred: true` marks the native one).
pub const DC_MODES: &str = "/sink/video/modes";

/// Both libraries' endpoint correlation ids: `[{"id": {"kind": "drm_connector", "name": …}}]`.
/// InputCaps' devices carry the same list.
pub const CORRELATION: &str = "/correlation";
/// AudioCaps' correlation kind for a Bluetooth device; its `address` is a sensitive value.
pub const AC_BLUETOOTH: &str = "bluez_device";
/// InputCaps' correlation kind for a Bluetooth device; its `address` is a sensitive value.
pub const INC_BLUETOOTH: &str = "bluetooth";

/// InputCaps: the device list; per device its id, class (wrapped) and origin.
pub const INC_DEVICES: &str = "/devices";
/// InputCaps device: `gamepad`, `keyboard`, `mouse`, `remote`, … (wrapped).
pub const INC_CLASS: &str = "/class";
/// InputCaps: CEC adapters (wrapped list), read only when the application opts in; each with its
/// `physical_address` (a number, `4096` for 1.0.0.0) and `devices` (`logical`, `physical_address`,
/// `osd_name`).
pub const INC_CEC: &str = "/remotes/cec";

/// The value of a wrapped field when its state is `known`.
pub fn known<'a>(doc: &'a Value, pointer: &str) -> Option<&'a Value> {
    let v = doc.pointer(pointer)?;
    (v.get("state").and_then(Value::as_str) == Some("known")).then(|| v.get("value"))?
}

/// A wrapped field's known string value.
pub fn known_str<'a>(doc: &'a Value, pointer: &str) -> Option<&'a str> {
    known(doc, pointer)?.as_str()
}

/// An array at `pointer` (plain, not wrapped), or empty.
pub fn list<'a>(doc: &'a Value, pointer: &str) -> &'a [Value] {
    doc.pointer(pointer)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// The `drm_connector` correlation id of an endpoint.
pub fn drm_connector(endpoint: &Value) -> Option<&str> {
    list(endpoint, CORRELATION).iter().find_map(|c| {
        (c.pointer("/id/kind").and_then(Value::as_str) == Some("drm_connector"))
            .then(|| c.pointer("/id/name").and_then(Value::as_str))?
    })
}

/// A CEC physical address: a 16-bit number in all three libraries (InputCaps since 1.1.0).
pub fn physical_address(v: &Value) -> Option<u16> {
    u16::try_from(v.as_u64()?).ok()
}

/// Whether an exported address (in the clear or as its hash) is a capture's placeholder. The
/// libraries' `capture` commands replace each hardware address by `00:00:5E:00:53:xx` (RFC 7042's
/// documentation range), numbered from 00 in every capture of every library. The first device of one
/// capture then has the same address as the first of any other, so a placeholder identifies nothing
/// outside its own capture. No real device has an address in that range.
fn capture_placeholder(value: &str) -> bool {
    static HASHES: OnceLock<HashSet<String>> = OnceLock::new();
    const RANGE: &str = "00:00:5E:00:53:";
    if value.len() == RANGE.len() + 2
        && value
            .get(..RANGE.len())
            .is_some_and(|p| p.eq_ignore_ascii_case(RANGE))
    {
        return true;
    }
    HASHES
        .get_or_init(|| {
            (0..=u8::MAX)
                .map(|n| {
                    let digest = Sha256::digest(format!("{RANGE}{n:02X}").as_bytes());
                    let hex: String = digest.iter().take(8).map(|b| format!("{b:02x}")).collect();
                    format!("sha256:{hex}")
                })
                .collect()
        })
        .contains(value)
}

/// The Bluetooth address of an endpoint or device, from its correlation id of `kind`, as the
/// library exported it: `("clear", "AA:BB:…")` or `("redacted", "sha256:…")`. Both libraries
/// bring the address to upper case before hashing, so equal pairs are the same device. The
/// literal `redacted` (a mask, not a hash) identifies nothing and gives None, and so does a
/// capture's placeholder address.
pub fn bluetooth_address<'a>(item: &'a Value, kind: &str) -> Option<(&'static str, &'a str)> {
    let found = list(item, CORRELATION).iter().find_map(|c| {
        if c.pointer("/id/kind").and_then(Value::as_str) != Some(kind) {
            return None;
        }
        let a = c.pointer("/id/address")?;
        if let Some(v) = a.get("clear").and_then(Value::as_str) {
            return Some(("clear", v));
        }
        a.get("redacted")
            .and_then(Value::as_str)
            .filter(|v| v.starts_with("sha256:"))
            .map(|v| ("redacted", v))
    });
    found.filter(|(_, v)| !capture_placeholder(v))
}

/// `a.b.c.d` for a physical address.
pub fn dotted(pa: u16) -> String {
    format!(
        "{:x}.{:x}.{:x}.{:x}",
        pa >> 12,
        (pa >> 8) & 0xF,
        (pa >> 4) & 0xF,
        pa & 0xF
    )
}

/// The parent of a physical address: its last non-zero nibble cleared (2.1.0.0 → 2.0.0.0 → 0.0.0.0).  pii-scan: allow (CEC physical addresses, not IPs)
/// None for the root (0.0.0.0) or the invalid address (f.f.f.f).
pub fn parent(pa: u16) -> Option<u16> {
    if pa == 0 || pa == 0xFFFF {
        return None;
    }
    let shift = (0..4).map(|i| i * 4).find(|s| (pa >> s) & 0xF != 0)?;
    Some(pa & !(0xF << shift))
}
