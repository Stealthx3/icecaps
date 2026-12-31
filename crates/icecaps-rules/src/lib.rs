// SPDX-License-Identifier: LGPL-2.1-or-later
//! IceCaps' cross-checks (`docs/design/P3-cross-checks.md`): pure rules from the three libraries'
//! snapshot JSON (what `ac_snapshot_json`, `dc_snapshot_json` and `inc_snapshot_json` return) to
//! the links of the combined snapshot. No I/O and no library calls.
//!
//! Every link has `kind`, `confidence` (`matched`, `likely`, `unknown`), `members`, `evidence` and,
//! for the kinds that answer a question, `result`. A rule reads a library value only when its state
//! is `known`; anything else makes the answer `unknown`, and the evidence names what was missing.

pub mod paths;
pub mod sections;

use paths::{
    BluetoothAddress, bluetooth_address, dotted, drm_connector, known, known_str, list, parent,
    physical_address,
};
use serde_json::{Value, json};

/// The three parts of a combined snapshot; a library left out is `None`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Parts<'a> {
    /// AudioCaps' snapshot.
    pub audio: Option<&'a Value>,
    /// DisplayCaps' snapshot.
    pub display: Option<&'a Value>,
    /// InputCaps' snapshot.
    pub input: Option<&'a Value>,
}

/// How sure a link is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Confidence {
    /// The data to tell is missing.
    Unknown,
    /// Inferred from the path.
    Likely,
    /// The same identity read in two libraries.
    Matched,
}

impl Confidence {
    fn as_str(self) -> &'static str {
        match self {
            Self::Matched => "matched",
            Self::Likely => "likely",
            Self::Unknown => "unknown",
        }
    }
}

fn member(part: &str, id: &str) -> Value {
    json!({ "part": part, "id": id })
}

fn link(
    kind: &str,
    c: Confidence,
    members: Vec<Value>,
    evidence: Vec<String>,
    result: Option<Value>,
) -> Value {
    let mut l =
        json!({ "kind": kind, "confidence": c.as_str(), "members": members, "evidence": evidence });
    if let Some(r) = result {
        l["result"] = r;
    }
    l
}

fn id(e: &Value) -> &str {
    e.get("id").and_then(Value::as_str).unwrap_or("")
}

/// AudioCaps playback endpoints on HDMI or DisplayPort with a sink attached (or a sink record).
fn hdmi_audio(audio: &Value) -> Vec<&Value> {
    list(audio, paths::AC_ENDPOINTS)
        .iter()
        .filter(|e| e.pointer(paths::AC_DIRECTION).and_then(Value::as_str) == Some("playback"))
        .filter(|e| known_str(e, paths::AC_TRANSPORT) == Some("hdmi_dp"))
        .filter(|e| {
            known(e, paths::AC_SINK_PRESENT).and_then(Value::as_bool) == Some(true)
                || known(e, paths::AC_SINK_KEY).is_some()
                || known(e, paths::AC_LINK).is_some()
        })
        .collect()
}

/// DisplayCaps endpoints that are connected.
fn connected(display: &Value) -> Vec<&Value> {
    list(display, paths::DC_ENDPOINTS)
        .iter()
        .filter(|e| known_str(e, paths::DC_STATUS) == Some("connected"))
        .collect()
}

/// A DisplayCaps endpoint's DRM connector: its correlation id, else its id (DisplayCaps names
/// endpoints by connector).
fn display_connector(e: &Value) -> &str {
    drm_connector(e).unwrap_or_else(|| id(e))
}

/// One audio endpoint paired with a display.
struct Pair<'a> {
    audio: &'a Value,
    display: Option<&'a Value>,
    confidence: Confidence,
    evidence: Vec<String>,
    /// Connected displays the endpoint's sink key fits when nothing says which one it plays on
    /// (then `display` is `None`); empty otherwise.
    candidates: Vec<&'a Value>,
}

/// Whether a sink key names a model only (`HEC-a030`), not a unit (`HEC-a030-<serial hash>`).
fn model_level(key: &str) -> bool {
    key.matches('-').count() == 1
}

/// The connected displays an audio endpoint's sink key fits without telling them apart. A key
/// identifies a display only when exactly one connected display has it, so this is empty then, and
/// when none fits. Several displays share a key when they state no serial, when they carry the
/// same filler serial, or when one display is on two connectors. A key without a serial also fits
/// every unit of its model.
fn undecided<'a>(key: &str, disps: &[&'a Value]) -> Vec<&'a Value> {
    let units = model_level(key).then(|| format!("{key}-"));
    let fits: Vec<(&Value, bool)> = disps
        .iter()
        .filter_map(|d| {
            let k = known_str(d, paths::DC_SINK_KEY)?;
            let unit = units.as_deref().is_some_and(|u| k.starts_with(u));
            (k == key || unit).then_some((*d, k == key))
        })
        .collect();
    match fits.as_slice() {
        [(_, true)] => Vec::new(),
        _ => fits.into_iter().map(|(d, _)| d).collect(),
    }
}

/// Endpoint ids as text: `a, b`.
fn ids(items: &[&Value]) -> String {
    items.iter().map(|d| id(d)).collect::<Vec<_>>().join(", ")
}

/// Same device: pairs HDMI/DP audio endpoints with connected displays.
fn pairs<'a>(
    audio: Option<&'a Value>,
    display: Option<&'a Value>,
) -> (Vec<Pair<'a>>, Vec<&'a Value>) {
    let auds = audio.map(hdmi_audio).unwrap_or_default();
    let disps = display.map(connected).unwrap_or_default();
    let mut used = vec![false; disps.len()];
    let mut out = Vec::new();
    for a in auds {
        let akey = known_str(a, paths::AC_SINK_KEY);
        let acon = drm_connector(a);
        let candidates = akey.map(|k| undecided(k, &disps)).unwrap_or_default();
        // A key that several displays share identifies none of them.
        let by_key = akey.filter(|_| candidates.is_empty()).and_then(|k| {
            disps
                .iter()
                .position(|d| known_str(d, paths::DC_SINK_KEY) == Some(k))
        });
        let by_con = acon.and_then(|c| disps.iter().position(|d| display_connector(d) == c));
        let pair = if let (Some(i), Some(k)) = (by_key, akey) {
            used[i] = true;
            Pair {
                audio: a,
                display: Some(disps[i]),
                confidence: Confidence::Matched,
                evidence: vec![format!("display and audio report the same sink key {k}")],
                candidates: Vec::new(),
            }
        } else if let (Some(i), Some(c)) = (by_con, acon) {
            used[i] = true;
            let dkey = known_str(disps[i], paths::DC_SINK_KEY);
            let why = match (akey, dkey) {
                (Some(x), Some(y)) if x == y => {
                    format!("the sink key {x} fits several connected displays")
                }
                (Some(x), Some(y)) => format!("their sink keys disagree: audio {x}, display {y}"),
                (None, Some(y)) => format!("the audio sink key is unknown (display {y})"),
                (Some(x), None) => format!("the display sink key is unknown (audio {x})"),
                (None, None) => "both sink keys are unknown".to_string(),
            };
            Pair {
                audio: a,
                display: Some(disps[i]),
                confidence: Confidence::Likely,
                evidence: vec![format!("both are on connector {c}"), why],
                candidates: Vec::new(),
            }
        } else if let (Some(k), false) = (akey, candidates.is_empty()) {
            let mut evidence = vec![format!(
                "can't tell which display it plays on: its sink key {k} fits {}",
                ids(&candidates)
            )];
            // The library's own reason, when it gives one.
            if let Some(from) = a.pointer(paths::AC_SINK_KEY_FROM).and_then(Value::as_str) {
                evidence.push(format!("AudioCaps: {from}"));
            }
            Pair {
                audio: a,
                display: None,
                confidence: Confidence::Unknown,
                evidence,
                candidates,
            }
        } else {
            let what = match (akey, acon) {
                (Some(k), Some(c)) => {
                    format!("no connected display reports sink key {k} or connector {c}")
                }
                (Some(k), None) => format!("no connected display reports sink key {k}"),
                (None, Some(c)) => {
                    format!("the audio sink key is unknown and no connected display is on {c}")
                }
                (None, None) => "the audio sink key and connector are unknown".to_string(),
            };
            let what = if display.is_none() {
                "DisplayCaps was left out".to_string()
            } else {
                what
            };
            Pair {
                audio: a,
                display: None,
                confidence: Confidence::Unknown,
                evidence: vec![what],
                candidates: Vec::new(),
            }
        };
        out.push(pair);
    }
    let alone = disps
        .iter()
        .zip(used)
        .filter(|(_, u)| !u)
        .map(|(d, _)| *d)
        .collect();
    (out, alone)
}

/// A connected display on HDMI: an HDMI connector, or, where the connector type doesn't say (a
/// virtual connector in a VM, or unknown), a TMDS limit from the EDID's HDMI blocks. A DisplayPort
/// monitor whose EDID also carries an HDMI block is not one.
fn is_hdmi(d: &Value) -> bool {
    match known_str(d, paths::DC_CONNECTOR) {
        Some("hdmi") => true,
        Some("virtual") | None => known(d, "/sink/link")
            .and_then(|l| l.get("max_tmds_character_rate_khz"))
            .is_some_and(|v| !v.is_null()),
        Some(_) => false,
    }
}

fn same_device(p: &Parts, pairs: &[Pair], alone: &[&Value]) -> Vec<Value> {
    let mut out = Vec::new();
    for pr in pairs {
        let mut m = vec![member("audio", id(pr.audio))];
        if let Some(d) = pr.display {
            m.insert(0, member("display", id(d)));
        }
        out.push(link(
            "same_device",
            pr.confidence,
            m,
            pr.evidence.clone(),
            None,
        ));
    }
    // An HDMI display with no audio partner: we can't tell where its sound is.
    if p.audio.is_some() {
        for d in alone.iter().filter(|d| is_hdmi(d)) {
            let shared: Vec<&Value> = pairs
                .iter()
                .filter(|pr| pr.candidates.iter().any(|c| id(c) == id(d)))
                .map(|pr| pr.audio)
                .collect();
            let ev = match known_str(d, paths::DC_SINK_KEY) {
                _ if !shared.is_empty() => format!(
                    "can't tell which HDMI/DP audio endpoint is this display's: the sink keys of {} fit it and don't single it out",
                    ids(&shared)
                ),
                Some(k) => format!(
                    "no HDMI/DP audio endpoint reports sink key {k} or connector {}",
                    display_connector(d)
                ),
                None => format!(
                    "the display's sink key is unknown and no audio endpoint is on {}",
                    display_connector(d)
                ),
            };
            out.push(link(
                "same_device",
                Confidence::Unknown,
                vec![member("display", id(d))],
                vec![ev],
                None,
            ));
        }
    }
    // CEC: the adapter on the endpoint's connector shares its physical address; the device at the
    // parent address is the box the connector plugs into.
    if let Some(inp) = p.input {
        let adapters = known(inp, paths::INC_CEC)
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice);
        for ad in adapters {
            let Some(pa) = ad.get("physical_address").and_then(physical_address) else {
                continue;
            };
            let on: Vec<&Pair> = pairs
                .iter()
                .filter(|pr| {
                    known(pr.audio, paths::AC_LINK)
                        .and_then(|l| l.get("physical_address"))
                        .and_then(physical_address)
                        == Some(pa)
                })
                .collect();
            if on.is_empty() {
                continue;
            }
            let node = ad.get("node").and_then(Value::as_str).unwrap_or("cec");
            let mut m = vec![member("input", &format!("cec:{node}"))];
            let mut ev = vec![format!(
                "CEC adapter {node} has the connector's physical address {}",
                dotted(pa)
            )];
            if let Some(pp) = parent(pa)
                && let Some(dev) = list(ad, "/devices")
                    .iter()
                    .find(|d| d.get("physical_address").and_then(physical_address) == Some(pp))
            {
                m.push(member("input", &format!("cec:{}", dotted(pp))));
                let name = dev
                    .get("osd_name")
                    .and_then(Value::as_str)
                    .unwrap_or("unnamed");
                ev.push(format!(
                    "the CEC device at {} (\"{name}\") is the box the connector plugs into",
                    dotted(pp)
                ));
            }
            let c = if on.len() == 1 {
                Confidence::Matched
            } else {
                Confidence::Likely
            };
            if on.len() > 1 {
                ev.push(format!("{} audio endpoints have that address", on.len()));
            }
            for pr in on {
                if let Some(d) = pr.display {
                    m.push(member("display", id(d)));
                }
                m.push(member("audio", id(pr.audio)));
            }
            out.push(link("same_device", c, m, ev, None));
        }
    }
    out.extend(bluetooth(p));
    out
}

/// Bluetooth: AudioCaps endpoints and InputCaps devices with the same address are one device (a
/// headset's audio and its media buttons). Both libraries export the address in upper case, or
/// its hash, so equal values match; a redaction policy that differs between the two libraries
/// (one in the clear, one hashed) matches nothing.
fn bluetooth(p: &Parts) -> Vec<Value> {
    let (Some(a), Some(inp)) = (p.audio, p.input) else {
        return Vec::new();
    };
    let audio = by_address("audio", list(a, paths::AC_ENDPOINTS), paths::AC_BLUETOOTH);
    let input = by_address("input", list(inp, paths::INC_DEVICES), paths::INC_BLUETOOTH);
    let mut out = Vec::new();
    for (addr, members) in &audio {
        let BluetoothAddress::Device(form, value) = addr else {
            continue;
        };
        let Some((_, devices)) = input.iter().find(|(d, _)| d == addr) else {
            continue;
        };
        let ev = if *form == "redacted" {
            format!("AudioCaps and InputCaps give the same Bluetooth address hash {value}")
        } else {
            "AudioCaps and InputCaps give the same Bluetooth address".to_string()
        };
        let m = members.iter().chain(devices).cloned().collect();
        out.push(link("same_device", Confidence::Matched, m, vec![ev], None));
    }
    // A numbered address can't be compared with the other library's. Say so, each device alone, when
    // the other side has a Bluetooth device it could have been.
    for (mine, others) in [(&audio, &input), (&input, &audio)] {
        if others.is_empty() {
            continue;
        }
        for (addr, members) in mine {
            if matches!(addr, BluetoothAddress::Numbered(_)) {
                let ev =
                    "can't tell which Bluetooth device this is in the other part: its address was \
                          numbered when the capture was made, and each library's capture numbers \
                          addresses on its own"
                        .to_string();
                out.push(link(
                    "same_device",
                    Confidence::Unknown,
                    members.clone(),
                    vec![ev],
                    None,
                ));
            }
        }
    }
    out
}

/// One part's Bluetooth items as members, grouped by address in the order they come.
fn by_address<'a>(
    part: &str,
    items: &'a [Value],
    kind: &str,
) -> Vec<(BluetoothAddress<'a>, Vec<Value>)> {
    let mut out: Vec<(BluetoothAddress, Vec<Value>)> = Vec::new();
    for item in items {
        let Some(addr) = bluetooth_address(item, kind) else {
            continue;
        };
        let m = member(part, id(item));
        match out.iter_mut().find(|(a, _)| *a == addr) {
            Some((_, members)) => members.push(m),
            None => out.push((addr, vec![m])),
        }
    }
    out
}

/// A delay a sink can state: HDMI's latency fields and the ELD's sync delay both end at 500 ms. A
/// value outside that is no delay, so it counts as not given.
fn delay_ms(v: &Value) -> Option<i64> {
    v.as_i64().filter(|ms| (0..=500).contains(ms))
}

fn av_sync(pairs: &[Pair]) -> Vec<Value> {
    let mut out = Vec::new();
    for pr in pairs {
        let a = pr.audio;
        let mut m = vec![member("audio", id(a))];
        if let Some(d) = pr.display {
            m.insert(0, member("display", id(d)));
        }
        let lk = known(a, paths::AC_LINK);
        let lat = |k: &str| lk.and_then(|l| l.get(k)).and_then(delay_ms);
        let down = known(a, paths::AC_DOWNSTREAM).and_then(Value::as_array);
        let (state, ms, ev) = if let Some(s) = known(a, paths::AC_SYNC_DELAY).and_then(delay_ms) {
            (
                "known",
                Some(s),
                vec![format!(
                    "the sink states an audio sync delay of {s} ms (ELD)"
                )],
            )
        } else if let (Some(v), Some(au)) = (lat("video_latency_ms"), lat("audio_latency_ms")) {
            let base = format!("the EDID gives video latency {v} ms and audio latency {au} ms");
            match down {
                Some(d) if d.is_empty() => (
                    "known",
                    Some(v - au),
                    vec![base, "nothing is behind the sink".into()],
                ),
                Some(d) => (
                    "estimated",
                    Some(v - au),
                    vec![
                        base,
                        format!(
                            "{} device(s) behind the sink may add their own latency",
                            d.len()
                        ),
                    ],
                ),
                None => (
                    "estimated",
                    Some(v - au),
                    vec![
                        base,
                        "devices behind the sink are unknown (CEC not read)".into(),
                    ],
                ),
            }
        } else {
            let why = match lk {
                None => "the HDMI link is unknown".to_string(),
                Some(_) => "the EDID gives no video and audio latency".to_string(),
            };
            (
                "unknown",
                None,
                vec!["the sink states no audio sync delay".into(), why],
            )
        };
        out.push(link(
            "av_sync",
            pr.confidence,
            m,
            ev,
            Some(json!({ "state": state, "audio_delay_ms": ms })),
        ));
    }
    out
}

fn audio_follows_picture(p: &Parts, pairs: &[Pair]) -> Option<Value> {
    let (audio, display) = (p.audio?, p.display);
    let r = |state: &str, c: Confidence, m: Vec<Value>, ev: Vec<String>| {
        Some(link(
            "audio_follows_picture",
            c,
            m,
            ev,
            Some(json!({ "state": state })),
        ))
    };
    let Some(display) = display else {
        return r(
            "unknown",
            Confidence::Unknown,
            vec![],
            vec!["DisplayCaps was left out".into()],
        );
    };
    let server = list(audio, paths::AC_SERVERS)
        .iter()
        .find(|s| s.pointer("/availability/state").and_then(Value::as_str) == Some("read"));
    let Some(server) = server else {
        return r(
            "unknown",
            Confidence::Unknown,
            vec![],
            vec!["no sound server was read".into()],
        );
    };
    let Some(sink) = known_str(server, "/default_sink") else {
        return r(
            "unknown",
            Confidence::Unknown,
            vec![],
            vec!["the sound server's default sink is unknown".into()],
        );
    };
    let Some(ep) = list(audio, paths::AC_ENDPOINTS)
        .iter()
        .find(|e| id(e) == sink)
    else {
        return r(
            "unknown",
            Confidence::Unknown,
            vec![],
            vec![format!("the default sink {sink} is not an endpoint")],
        );
    };
    let m = vec![member("audio", sink)];
    if ep.get("class").and_then(Value::as_str) == Some("virtual") {
        return r(
            "unknown",
            Confidence::Unknown,
            m,
            vec![format!(
                "the default sink {sink} is a virtual node; where it plays is not reported"
            )],
        );
    }
    let shown: Vec<&str> = connected(display).iter().map(|d| id(d)).collect();
    match known_str(ep, paths::AC_TRANSPORT) {
        Some("hdmi_dp") => match pairs.iter().find(|pr| id(pr.audio) == sink) {
            Some(pr) if pr.display.is_some() && pr.confidence > Confidence::Unknown => {
                let d = id(pr.display.unwrap_or(&Value::Null)).to_string();
                let mut m = m;
                m.push(member("display", &d));
                r(
                    "to_display",
                    pr.confidence,
                    m,
                    vec![format!("the default sink {sink} is display {d}'s audio")],
                )
            }
            Some(pr) if !pr.candidates.is_empty() => r(
                "unknown",
                Confidence::Unknown,
                m,
                vec![format!(
                    "can't tell which display the default sink {sink} plays on: its sink key fits {}",
                    ids(&pr.candidates)
                )],
            ),
            _ => r(
                "other_device",
                Confidence::Likely,
                m,
                vec![format!(
                    "warning: the default sink {sink} is HDMI/DP audio to a device that is none of the connected displays ({})",
                    if shown.is_empty() {
                        "none".to_string()
                    } else {
                        shown.join(", ")
                    }
                )],
            ),
        },
        Some(t @ ("analog" | "usb" | "bluetooth")) => r(
            "elsewhere",
            Confidence::Matched,
            m,
            vec![format!(
                "the default sink {sink} is {t} audio, not a display"
            )],
        ),
        Some(t) => r(
            "unknown",
            Confidence::Unknown,
            m,
            vec![format!("the default sink {sink} has transport {t}")],
        ),
        None => r(
            "unknown",
            Confidence::Unknown,
            m,
            vec![format!("the default sink {sink}'s transport is unknown")],
        ),
    }
}

/// The facts the setup table reads.
struct Facts {
    displays: usize,
    panel_800p: Option<String>,
    internal: Option<String>,
    hdmi_display: Option<String>,
    gamepad: bool,
    keyboard: bool,
    mouse: bool,
    remote: bool,
    analog_out: bool,
    hdmi_audio_linked: bool,
    input_known: bool,
    audio_known: bool,
}

fn facts(p: &Parts, pairs: &[Pair]) -> Facts {
    let disps = p.display.map(connected).unwrap_or_default();
    let native = |d: &Value| {
        known(d, paths::DC_MODES)
            .and_then(Value::as_array)
            .and_then(|ms| {
                ms.iter()
                    .find(|m| m.get("preferred").and_then(Value::as_bool) == Some(true))
            })
            .map(|m| {
                (
                    m["width"].as_u64().unwrap_or(0),
                    m["height"].as_u64().unwrap_or(0),
                )
            })
    };
    let internal = |d: &Value| {
        d.get("class").and_then(Value::as_str) == Some("internal")
            || matches!(
                known_str(d, paths::DC_CONNECTOR),
                Some("edp" | "lvds" | "dsi")
            )
    };
    let classes: Vec<&str> = p
        .input
        .map(|i| {
            list(i, paths::INC_DEVICES)
                .iter()
                .filter_map(|d| known_str(d, paths::INC_CLASS))
                .collect()
        })
        .unwrap_or_default();
    let has = |c: &str| classes.contains(&c);
    Facts {
        displays: disps.len(),
        panel_800p: disps
            .iter()
            .find(|d| native(d) == Some((1280, 800)))
            .map(|d| id(d).to_string()),
        internal: disps
            .iter()
            .find(|d| internal(d))
            .map(|d| id(d).to_string()),
        hdmi_display: disps.iter().find(|d| is_hdmi(d)).map(|d| id(d).to_string()),
        gamepad: has("gamepad"),
        keyboard: has("keyboard"),
        mouse: has("mouse"),
        remote: has("remote"),
        analog_out: p.audio.is_some_and(|a| {
            list(a, paths::AC_ENDPOINTS).iter().any(|e| {
                e.pointer(paths::AC_DIRECTION).and_then(Value::as_str) == Some("playback")
                    && known_str(e, paths::AC_TRANSPORT) == Some("analog")
            })
        }),
        hdmi_audio_linked: pairs.iter().any(|pr| pr.display.is_some()),
        input_known: p.input.is_some(),
        audio_known: p.audio.is_some(),
    }
}

/// One row of the setup table: name, core evidence (all needed for `likely`), extra evidence
/// (all of core and extra make `matched`). Each piece is (holds, sentence).
type Row = (&'static str, Vec<(bool, String)>, Vec<(bool, String)>);

fn setup(p: &Parts, pairs: &[Pair]) -> Value {
    let f = facts(p, pairs);
    let panel = f.panel_800p.clone().unwrap_or_default();
    let rows: Vec<Row> = vec![
        (
            "deck_handheld",
            vec![
                (
                    f.panel_800p.is_some() && f.displays == 1,
                    format!("a 1280x800 panel ({panel}) is the only connected display"),
                ),
                (f.gamepad, "a gamepad".into()),
            ],
            vec![
                (
                    f.internal.is_some(),
                    "the panel is internal (eDP, LVDS or DSI)".into(),
                ),
                (f.analog_out, "built-in analog speakers".into()),
            ],
        ),
        (
            "deck_docked",
            vec![
                (
                    f.panel_800p.is_some() && f.displays > 1,
                    format!("a 1280x800 panel ({panel}) beside another display"),
                ),
                (f.gamepad, "a gamepad".into()),
            ],
            vec![(
                f.internal.is_some(),
                "the panel is internal (eDP, LVDS or DSI)".into(),
            )],
        ),
        (
            "desk",
            vec![
                (
                    f.displays >= 1 && f.internal.is_none() && f.panel_800p.is_none(),
                    "an external display".into(),
                ),
                (f.keyboard && f.mouse, "a keyboard and a mouse".into()),
                (!f.gamepad, "no gamepad".into()),
            ],
            vec![(!f.remote, "no remote (an IR receiver or CEC remote)".into())],
        ),
        (
            "living_room",
            vec![
                (
                    f.hdmi_display.is_some(),
                    format!(
                        "an HDMI display ({})",
                        f.hdmi_display.clone().unwrap_or_default()
                    ),
                ),
                (f.gamepad || f.remote, "a gamepad or a remote".into()),
            ],
            vec![
                (f.remote, "a remote".into()),
                (f.hdmi_audio_linked, "HDMI audio linked to a display".into()),
            ],
        ),
    ];
    for (name, core, extra) in rows {
        if core.iter().all(|(ok, _)| *ok) {
            let all = extra.iter().all(|(ok, _)| *ok);
            let mut ev: Vec<String> = core.iter().map(|(_, s)| s.clone()).collect();
            for (ok, s) in &extra {
                ev.push(if *ok {
                    s.clone()
                } else {
                    format!("not seen: {s}")
                });
            }
            let c = if all {
                Confidence::Matched
            } else {
                Confidence::Likely
            };
            return link("setup", c, vec![], ev, Some(json!({ "name": name })));
        }
    }
    let mut ev = vec!["no setup's core evidence is all there".to_string()];
    for (known_part, name) in [
        (p.display.is_some(), "DisplayCaps"),
        (f.input_known, "InputCaps"),
        (f.audio_known, "AudioCaps"),
    ] {
        if !known_part {
            ev.push(format!("{name} was left out"));
        }
    }
    link(
        "setup",
        Confidence::Unknown,
        vec![],
        ev,
        Some(json!({ "name": null })),
    )
}

/// The links of a combined snapshot, in a stable order: same device, audio-video sync, audio
/// follows the picture, setup.
pub fn links(p: &Parts) -> Vec<Value> {
    let (pairs, alone) = pairs(p.audio, p.display);
    let mut out = same_device(p, &pairs, &alone);
    out.extend(av_sync(&pairs));
    out.extend(audio_follows_picture(p, &pairs));
    out.push(setup(p, &pairs));
    out
}

/// The display endpoint `same_device` pairs with an audio endpoint (matched or likely).
pub fn linked_display(p: &Parts, audio_id: &str) -> Option<String> {
    let (pairs, _) = pairs(p.audio, p.display);
    pairs
        .iter()
        .find(|pr| id(pr.audio) == audio_id && pr.confidence > Confidence::Unknown)
        .and_then(|pr| pr.display)
        .map(|d| id(d).to_string())
}

#[cfg(test)]
mod tests;
