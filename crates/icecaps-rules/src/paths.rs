// SPDX-License-Identifier: LGPL-2.1-or-later
//! Every field the rules read, in one place: the libraries' snapshot JSON as their C ABI returns
//! it (AudioCaps 1.1.5, DisplayCaps 1.1.1, InputCaps 1.1.2). When a refinement pass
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

/// What a library's exported Bluetooth address says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BluetoothAddress<'a> {
    /// The device's address, as exported: `("clear", "AA:BB:…")` or `("redacted", "sha256:…")`.
    /// Both libraries bring it to upper case before hashing, so equal values are the same device.
    Device(&'static str, &'a str),
    /// A number a capture gave the device. It means something inside that capture only.
    Numbered(&'a str),
}

/// Whether an exported address is a capture's placeholder. The libraries' `capture` commands replace
/// each hardware address by `00:00:5E:00:53:NN` (RFC 7042's documentation range), numbered from 00
/// in every capture of every library, so the first device of one capture has the same address as
/// the first of any other. A replay gives it as it is, or as its hash (InputCaps up to 1.1.2,
/// AudioCaps). Any separator and either case count. No real device has an address in that range.
fn capture_placeholder(value: &str) -> bool {
    static HASHES: OnceLock<HashSet<String>> = OnceLock::new();
    const RANGE: &str = "00:00:5E:00:53:";
    let plain = value.replace(['-', '_'], ":");
    if plain.len() == RANGE.len() + 2
        && plain
            .get(..RANGE.len())
            .is_some_and(|p| p.eq_ignore_ascii_case(RANGE))
    {
        return true;
    }
    HASHES
        .get_or_init(|| {
            let mut all = HashSet::new();
            for n in 0..=u8::MAX {
                for sep in [":", "-", "_"] {
                    let upper = format!("{RANGE}{n:02X}").replace(':', sep);
                    for spelling in [upper.to_ascii_lowercase(), upper] {
                        let digest = Sha256::digest(spelling.as_bytes());
                        let hex: String =
                            digest.iter().take(8).map(|b| format!("{b:02x}")).collect();
                        all.insert(format!("sha256:{hex}"));
                    }
                }
            }
            all
        })
        .contains(value)
}

/// The Bluetooth address of an endpoint or device, from its correlation id of `kind`. None without
/// one, and for the literal `redacted` (a mask, not a hash).
pub fn bluetooth_address<'a>(item: &'a Value, kind: &str) -> Option<BluetoothAddress<'a>> {
    list(item, CORRELATION).iter().find_map(|c| {
        if c.pointer("/id/kind").and_then(Value::as_str) != Some(kind) {
            return None;
        }
        let a = c.pointer("/id/address")?;
        let text = |form: &str| a.get(form).and_then(Value::as_str);
        let (form, value) = match (text("clear"), text("redacted")) {
            (Some(v), _) => ("clear", v),
            (None, Some(v)) => ("redacted", v),
            (None, None) => return None,
        };
        if capture_placeholder(value) {
            Some(BluetoothAddress::Numbered(value))
        } else if form == "clear" || value.starts_with("sha256:") {
            Some(BluetoothAddress::Device(form, value))
        } else {
            None
        }
    })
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
