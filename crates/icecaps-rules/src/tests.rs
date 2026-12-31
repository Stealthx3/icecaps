// SPDX-License-Identifier: LGPL-2.1-or-later
//! One case per row of each rule table in `docs/design/P3-cross-checks.md`, on hand-made snapshot
//! fragments shaped like the libraries' JSON. Every check has at least one `unknown` case.

use super::*;

fn kv(v: Value) -> Value {
    json!({ "state": "known", "value": v })
}

fn unk() -> Value {
    json!({ "state": "unknown", "reason": "not_exposed" })
}

fn corr(con: &str) -> Value {
    json!([{ "id": { "kind": "drm_connector", "name": con }, "confidence": "inferred" }])
}

/// An AudioCaps HDMI/DP playback endpoint.
fn ac_hdmi(id: &str, key: Option<&str>, con: Option<&str>, link: Option<Value>) -> Value {
    json!({
        "id": id, "class": "hardware", "direction": "playback", "transport": kv(json!("hdmi_dp")),
        "correlation": con.map_or(json!([]), corr),
        "sink": {
            "identity": { "sink_key": key.map_or_else(unk, |k| kv(json!(k))) },
            "sync_delay_ms": unk(), "downstream": unk(),
            "link": link.map_or_else(unk, kv),
        },
        "sink_presence": { "present": kv(json!(true)) },
    })
}

fn ac_plain(id: &str, transport: &str, class: &str) -> Value {
    json!({ "id": id, "class": class, "direction": "playback", "transport": kv(json!(transport)) })
}

fn audio(eps: Vec<Value>, default_sink: Option<&str>) -> Value {
    let servers = match default_sink {
        Some(s) => {
            json!([{ "server": "pipe_wire", "availability": { "state": "read" }, "default_sink": kv(json!(s)) }])
        }
        None => json!([]),
    };
    json!({ "endpoints": eps, "servers": servers })
}

/// A DisplayCaps connected endpoint.
fn dc(id: &str, connector: &str, key: Option<&str>, native: (u64, u64)) -> Value {
    json!({
        "id": id, "class": if matches!(connector, "edp") { "internal" } else if connector == "virtual" { "virtual" } else { "external" },
        "connector": kv(json!(connector)), "status": kv(json!("connected")),
        "correlation": corr(id),
        "sink": {
            "identity": { "sink_key": key.map_or_else(unk, |k| kv(json!(k))) },
            "video": { "modes": kv(json!([{ "width": native.0, "height": native.1, "preferred": true }])) },
            "link": kv(json!({})),
        },
    })
}

fn display(eps: Vec<Value>) -> Value {
    json!({ "endpoints": eps })
}

fn input(classes: &[&str], cec: Option<Value>) -> Value {
    let devices: Vec<Value> = classes
        .iter()
        .enumerate()
        .map(|(i, c)| json!({ "id": format!("input:dev{i}"), "class": kv(json!(c)) }))
        .collect();
    json!({ "devices": devices, "remotes": { "lirc": unk(), "cec": cec.map_or_else(unk, kv) } })
}

fn of<'a>(links: &'a [Value], kind: &str) -> Vec<&'a Value> {
    links.iter().filter(|l| l["kind"] == kind).collect()
}

fn run(a: Option<&Value>, d: Option<&Value>, i: Option<&Value>) -> Vec<Value> {
    links(&Parts {
        audio: a,
        display: d,
        input: i,
    })
}

// ---- same device ----

#[test]
fn same_key_is_matched() {
    let a = audio(
        vec![ac_hdmi(
            "alsa:card1/pcm3p",
            Some("SAM-711a"),
            Some("card1-DP-2"),
            None,
        )],
        None,
    );
    let d = display(vec![dc(
        "card1-DP-2",
        "display_port",
        Some("SAM-711a"),
        (3440, 1440),
    )]);
    let l = run(Some(&a), Some(&d), None);
    let s = of(&l, "same_device");
    assert_eq!(s.len(), 1);
    assert_eq!(s[0]["confidence"], "matched");
    assert_eq!(s[0]["members"][0]["id"], "card1-DP-2");
    assert!(s[0]["evidence"][0].as_str().unwrap().contains("SAM-711a"));
}

#[test]
fn shared_connector_with_disagreeing_keys_is_likely() {
    let a = audio(
        vec![ac_hdmi(
            "alsa:card0/pcm3p",
            Some("HEC-a030"),
            Some("card0-HDMI-A-1"),
            None,
        )],
        None,
    );
    let d = display(vec![dc(
        "card0-HDMI-A-1",
        "hdmi",
        Some("HEC-ffff"),
        (3840, 2160),
    )]);
    let s = run(Some(&a), Some(&d), None);
    let s = of(&s, "same_device");
    assert_eq!(s[0]["confidence"], "likely");
    assert!(s[0]["evidence"][1].as_str().unwrap().contains("disagree"));
}

#[test]
fn shared_connector_with_unknown_key_is_likely() {
    let a = audio(
        vec![ac_hdmi(
            "alsa:card0/pcm3p",
            None,
            Some("card0-HDMI-A-1"),
            None,
        )],
        None,
    );
    let d = display(vec![dc(
        "card0-HDMI-A-1",
        "hdmi",
        Some("HEC-a030"),
        (3840, 2160),
    )]);
    let l = run(Some(&a), Some(&d), None);
    assert_eq!(of(&l, "same_device")[0]["confidence"], "likely");
}

#[test]
fn no_partner_is_unknown_both_ways() {
    // The kit's case: a generic ELD identity on an audio card with no DRM connector, and an HDMI TV.
    let a = audio(
        vec![ac_hdmi("alsa:card0/pcm3p", Some("DMK-0001"), None, None)],
        None,
    );
    let mut tv = dc("Virtual-1", "virtual", Some("LNX-1003"), (3840, 2160));
    tv["sink"]["link"] = kv(json!({ "max_tmds_character_rate_khz": 600000 }));
    let d = display(vec![tv]);
    let l = run(Some(&a), Some(&d), None);
    let s = of(&l, "same_device");
    assert_eq!(s.len(), 2);
    assert!(s.iter().all(|x| x["confidence"] == "unknown"));
    assert_eq!(s[0]["members"][0]["part"], "audio");
    assert_eq!(s[1]["members"][0]["part"], "display");
}

#[test]
fn a_dp_monitor_with_an_hdmi_block_is_not_an_hdmi_display() {
    let a = audio(vec![], None);
    let mut dp = dc("card1-DP-3", "display_port", Some("GSM-5be5"), (1920, 1080));
    dp["sink"]["link"] = kv(json!({ "max_tmds_character_rate_khz": 340000 }));
    let d = display(vec![dp]);
    let l = run(Some(&a), Some(&d), None);
    assert!(of(&l, "same_device").is_empty());
}

#[test]
fn a_dp_monitor_without_audio_makes_no_link() {
    let a = audio(vec![], None);
    let d = display(vec![dc(
        "card1-DP-3",
        "display_port",
        Some("GSM-5be5"),
        (1920, 1080),
    )]);
    let l = run(Some(&a), Some(&d), None);
    assert!(of(&l, "same_device").is_empty());
}

#[test]
fn cec_adapter_and_parent_device_join_the_box() {
    let link = json!({ "connector": "card0-HDMI-A-1", "physical_address": 8192 });
    let a = audio(
        vec![ac_hdmi(
            "alsa:card0/pcm3p",
            Some("HEC-a030"),
            Some("card0-HDMI-A-1"),
            Some(link),
        )],
        None,
    );
    let d = display(vec![dc(
        "card0-HDMI-A-1",
        "hdmi",
        Some("HEC-a030"),
        (3840, 2160),
    )]);
    let cec = json!([{ "node": "cec0", "physical_address": 8192, "devices": [
        { "logical": { "address": 0, "device_type": "tv" }, "physical_address": 0, "osd_name": "TV A" },
        { "logical": { "address": 5, "device_type": "audio_system" }, "physical_address": 4096, "osd_name": "AVR" }
    ] }]);
    let i = input(&["remote"], Some(cec));
    let l = run(Some(&a), Some(&d), Some(&i));
    let s = of(&l, "same_device");
    let c = s
        .iter()
        .find(|x| x["members"][0]["id"] == "cec:cec0")
        .unwrap();
    assert_eq!(c["confidence"], "matched");
    let ids: Vec<&str> = c["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "cec:cec0",
            "cec:0.0.0.0",
            "card0-HDMI-A-1",
            "alsa:card0/pcm3p"
        ]
    );
    assert!(c["evidence"][1].as_str().unwrap().contains("TV A"));
}

#[test]
fn cec_address_on_two_endpoints_is_likely() {
    let l1 = json!({ "physical_address": 4096 });
    let a = audio(
        vec![
            ac_hdmi("alsa:card0/pcm3p", Some("AAA-0001"), None, Some(l1.clone())),
            ac_hdmi("alsa:card0/pcm7p", Some("BBB-0002"), None, Some(l1)),
        ],
        None,
    );
    let i = input(
        &[],
        Some(json!([{ "node": "cec0", "physical_address": 4096, "devices": [] }])),
    );
    let l = run(Some(&a), None, Some(&i));
    let c = of(&l, "same_device")
        .into_iter()
        .find(|x| x["members"][0]["id"] == "cec:cec0")
        .unwrap();
    assert_eq!(c["confidence"], "likely");
}

#[test]
fn cec_not_read_adds_nothing() {
    let link = json!({ "physical_address": 8192 });
    let a = audio(
        vec![ac_hdmi(
            "alsa:card0/pcm3p",
            Some("HEC-a030"),
            None,
            Some(link),
        )],
        None,
    );
    let i = input(&["gamepad"], None);
    let l = run(Some(&a), None, Some(&i));
    assert!(
        of(&l, "same_device")
            .iter()
            .all(|x| x["members"][0]["part"] != "input")
    );
}

#[test]
fn physical_address_forms() {
    assert_eq!(paths::physical_address(&json!(8192)), Some(0x2000));
    assert_eq!(paths::physical_address(&json!(0xFFFF)), Some(0xFFFF));
    // Dotted text was InputCaps 1.0.0's form; since 1.1.0 every library gives a number.
    assert_eq!(paths::physical_address(&json!("2.1.0.0")), None); // pii-scan: allow (CEC physical address, not an IP)
    assert_eq!(paths::physical_address(&json!(70000)), None);
    assert_eq!(paths::parent(0x2100), Some(0x2000));
    assert_eq!(paths::parent(0x2000), Some(0));
    assert_eq!(paths::parent(0), None);
    assert_eq!(paths::dotted(0x2100), "2.1.0.0"); // pii-scan: allow (CEC physical address, not an IP)
}

// ---- same device: two displays of one model ----

const MODEL: &str = "HEC-a030";

/// Two HDMI audio outputs with one sink key and no connector (AudioCaps 1.1.4), the first one the
/// default sink.
fn two_outputs(key: &str) -> Value {
    let mut eps = vec![
        ac_hdmi("alsa:card0/pcm3p", Some(key), None, None),
        ac_hdmi("alsa:card0/pcm7p", Some(key), None, None),
    ];
    for e in &mut eps {
        e["sink"]["identity"]["sink_key"]["provenance"] = json!({ "source": { "kind": "derived", "from": "2 connected displays are this model" } });
    }
    audio(eps, Some("alsa:card0/pcm3p"))
}

fn two_displays(first: &str, second: &str) -> Value {
    display(vec![
        dc("card0-HDMI-A-1", "hdmi", Some(first), (3840, 2160)),
        dc("card0-HDMI-A-2", "hdmi", Some(second), (3840, 2160)),
    ])
}

#[test]
fn two_displays_of_one_model_join_nothing_and_say_why() {
    let a = two_outputs(MODEL);
    for d in [
        two_displays("HEC-a030-1111111111111111", "HEC-a030-2222222222222222"),
        two_displays(MODEL, MODEL), // displays that state no serial
        two_displays(MODEL, "HEC-a030-2222222222222222"),
    ] {
        assert_undecided(&a, &d);
    }
}

/// Both displays carry the filler serial `01 01 01 01`, so all four keys are the same one, serial
/// hash included (AudioCaps 1.1.4 leaves out only the connector then).
#[test]
fn a_shared_filler_serial_joins_nothing_either() {
    let filler = "HEC-a030-3333333333333333";
    assert_undecided(&two_outputs(filler), &two_displays(filler, filler));
}

/// Two outputs and two displays, none of them joined, and every answer says it can't tell.
fn assert_undecided(a: &Value, d: &Value) {
    let links = run(Some(a), Some(d), None);
    let same = of(&links, "same_device");
    assert_eq!(same.len(), 4, "two outputs and two displays, each alone");
    for l in &same {
        assert_eq!(l["confidence"], "unknown");
        assert_eq!(l["members"].as_array().unwrap().len(), 1);
        let ev = l["evidence"].to_string();
        assert!(ev.contains("can't tell which"), "{ev}");
    }
    let ev = same[0]["evidence"].to_string();
    assert!(ev.contains("card0-HDMI-A-1, card0-HDMI-A-2"), "{ev}");
    assert!(
        ev.contains("AudioCaps: 2 connected displays are this model"),
        "{ev}"
    );
    // The sound is on one of them, so there is no warning about another device.
    let f = follows(a, Some(d));
    assert_eq!(f["result"]["state"], "unknown");
    assert!(!f.to_string().contains("warning:"));
    let p = Parts {
        audio: Some(a),
        display: Some(d),
        input: None,
    };
    assert_eq!(linked_display(&p, "alsa:card0/pcm3p"), None);
}

#[test]
fn a_connector_still_tells_same_model_displays_apart() {
    let a = audio(
        vec![ac_hdmi(
            "alsa:card0/pcm7p",
            Some(MODEL),
            Some("card0-HDMI-A-2"),
            None,
        )],
        None,
    );
    let d = two_displays(MODEL, MODEL);
    let links = run(Some(&a), Some(&d), None);
    let l = of(&links, "same_device")[0];
    assert_eq!(l["confidence"], "likely");
    assert_eq!(l["members"][0]["id"], "card0-HDMI-A-2");
}

#[test]
fn one_display_of_the_model_beside_another_model_still_matches() {
    let a = audio(
        vec![ac_hdmi("alsa:card0/pcm3p", Some(MODEL), None, None)],
        None,
    );
    let d = two_displays("SAM-711a", MODEL);
    let links = run(Some(&a), Some(&d), None);
    let l = of(&links, "same_device")[0];
    assert_eq!(l["confidence"], "matched");
    assert_eq!(l["members"][0]["id"], "card0-HDMI-A-2");
}

// ---- same device: Bluetooth ----

fn bt(kind: &str, form: &str, value: &str) -> Value {
    json!([{ "id": { "kind": kind, "address": { "kind": "bluetooth_address", form: value } }, "confidence": "measured" }])
}

fn ac_bt(id: &str, form: &str, value: &str) -> Value {
    let mut e = ac_plain(id, "bluetooth", "hardware");
    e["correlation"] = bt("bluez_device", form, value);
    e
}

fn inc_bt(id: &str, form: &str, value: &str) -> Value {
    json!({ "id": id, "class": kv(json!("remote")), "correlation": bt("bluetooth", form, value) })
}

fn bt_links(a: &Value, i: &Value) -> Vec<Value> {
    run(Some(a), None, Some(i))
        .into_iter()
        .filter(|l| {
            l["kind"] == "same_device"
                && l["members"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|m| m["part"] == "input")
        })
        .collect()
}

#[test]
fn bluetooth_hash_joins_audio_and_buttons() {
    let h = "sha256:0123456789abcdef";
    let a = audio(
        vec![
            ac_bt("bt:a2dp", "redacted", h),
            ac_bt("bt:hfp", "redacted", h),
        ],
        None,
    );
    let i = json!({ "devices": [inc_bt("bluetooth-0123", "redacted", h)] });
    let l = bt_links(&a, &i);
    assert_eq!(l.len(), 1);
    assert_eq!(l[0]["confidence"], "matched");
    assert_eq!(
        l[0]["members"],
        json!([
            { "part": "audio", "id": "bt:a2dp" },
            { "part": "audio", "id": "bt:hfp" },
            { "part": "input", "id": "bluetooth-0123" }
        ])
    );
    assert!(l[0]["evidence"][0].as_str().unwrap().contains(h));
}

#[test]
fn bluetooth_in_the_clear_joins_without_naming_the_address() {
    let mac = "00:11:22:33:44:55"; // pii-scan: allow (synthetic test address)
    let a = audio(vec![ac_bt("bt:x", "clear", mac)], None);
    let i = json!({ "devices": [inc_bt("bluetooth-x", "clear", mac)] });
    let l = bt_links(&a, &i);
    assert_eq!(l.len(), 1);
    assert!(!l[0]["evidence"][0].as_str().unwrap().contains(mac));
}

/// Every form a replayed capture's first address can arrive in: as InputCaps passes it on from its
/// next version, in the clear, and hashed (AudioCaps, and InputCaps up to 1.1.1). The hash was
/// computed apart from the code: SHA-256 of 00:00:5E:00:53:00, first 16 digits.
const NUMBERED: [(&str, &str); 5] = [
    ("redacted", "00:00:5E:00:53:00"),
    ("redacted", "sha256:0bb982591cdcb4e6"),
    ("clear", "00:00:5E:00:53:00"),
    ("clear", "00-00-5e-00-53-00"),
    ("clear", "00_00_5E_00_53_00"),
];

/// Nothing joined, and every link says why.
fn assert_numbered(a: &Value, i: &Value, devices: usize) {
    let links: Vec<Value> = run(Some(a), None, Some(i))
        .into_iter()
        .filter(|l| l["kind"] == "same_device")
        .collect();
    assert_eq!(links.len(), devices, "{links:?}");
    for l in &links {
        assert_eq!(l["confidence"], "unknown", "{l}");
        let parts: Vec<&Value> = l["members"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| &m["part"])
            .collect();
        assert!(parts.iter().all(|p| *p == parts[0]), "one part only: {l}");
        let ev = l["evidence"][0].as_str().unwrap();
        assert!(ev.contains("numbered when the capture was made"), "{ev}");
    }
}

/// Two captures whose first Bluetooth devices are different ones: a headset in the audio part, a pad
/// in the input part (its headset came second). Both have number 00, and must not match on it.
#[test]
fn captures_whose_first_devices_differ_join_nothing() {
    for (af, av) in NUMBERED {
        for (inf, inv) in NUMBERED {
            let a = audio(vec![ac_bt("bt:headset", af, av)], None);
            let i = json!({ "devices": [
                inc_bt("bluetooth-pad", inf, inv),
                inc_bt("bluetooth-headset", "redacted", "00:00:5E:00:53:01"),
            ] });
            assert_numbered(&a, &i, 3);
        }
    }
}

/// Two captures whose first devices are one and the same headset. The numbers are equal here too, but
/// they look just as in the case above, so the answer is the same: can't tell. Both of the headset's
/// audio endpoints stay together, since they come from one capture.
#[test]
fn captures_whose_first_devices_are_the_same_say_they_cannot_tell() {
    for (form, value) in NUMBERED {
        let a = audio(
            vec![
                ac_bt("bt:headset-a2dp", form, value),
                ac_bt("bt:headset-hfp", form, value),
            ],
            None,
        );
        let i = json!({ "devices": [inc_bt("bluetooth-headset", form, value)] });
        assert_numbered(&a, &i, 2);
        let l = run(Some(&a), None, Some(&i));
        assert_eq!(
            of(&l, "same_device")[0]["members"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }
}

#[test]
fn numbered_addresses_beside_real_ones() {
    // The last number, hashed; and nothing to say when the other part has no Bluetooth device.
    let a = audio(
        vec![ac_bt("bt:x", "redacted", "sha256:04431b247b5b4e00")],
        None,
    );
    let i = json!({ "devices": [inc_bt("bluetooth-x", "redacted", "sha256:04431b247b5b4e00")] });
    assert_numbered(&a, &i, 2);
    let none = json!({ "devices": [] });
    assert!(of(&run(Some(&a), None, Some(&none)), "same_device").is_empty());
    // The address next to the range is an ordinary one, and still joins.
    let near = "00:00:5E:00:54:00"; // pii-scan: allow (synthetic test address)
    let a = audio(vec![ac_bt("bt:x", "clear", near)], None);
    let i = json!({ "devices": [inc_bt("bluetooth-x", "clear", near)] });
    let l = bt_links(&a, &i);
    assert_eq!((l.len(), &l[0]["confidence"]), (1, &json!("matched")));
}

#[test]
fn bluetooth_different_devices_policies_or_masks_join_nothing() {
    let a = audio(
        vec![ac_bt("bt:x", "redacted", "sha256:aaaaaaaaaaaaaaaa")],
        None,
    );
    // another device
    let i = json!({ "devices": [inc_bt("bluetooth-y", "redacted", "sha256:bbbbbbbbbbbbbbbb")] });
    assert!(bt_links(&a, &i).is_empty());
    // one library hashed, the other in the clear
    let i = json!({ "devices": [inc_bt("bluetooth-y", "clear", "sha256:aaaaaaaaaaaaaaaa")] });
    assert!(bt_links(&a, &i).is_empty());
    // a mask identifies nothing
    let a = audio(vec![ac_bt("bt:x", "redacted", "redacted")], None);
    let i = json!({ "devices": [inc_bt("bluetooth-y", "redacted", "redacted")] });
    assert!(bt_links(&a, &i).is_empty());
    // InputCaps left out
    assert!(run(Some(&a), None, None).iter().all(|l| {
        l["members"]
            .as_array()
            .unwrap()
            .iter()
            .all(|m| m["part"] != "input")
    }));
}

// ---- audio-video sync ----

fn sync_of(ep: Value) -> Value {
    let a = audio(vec![ep], None);
    let l = run(Some(&a), None, None);
    of(&l, "av_sync")[0].clone()
}

#[test]
fn eld_sync_delay_is_known() {
    let mut ep = ac_hdmi("alsa:card0/pcm3p", Some("HEC-a030"), None, None);
    ep["sink"]["sync_delay_ms"] = kv(json!(60));
    let s = sync_of(ep);
    assert_eq!(
        s["result"],
        json!({ "state": "known", "audio_delay_ms": 60 })
    );
}

#[test]
fn edid_latencies_with_nothing_downstream_are_known() {
    let mut ep = ac_hdmi(
        "alsa:card0/pcm3p",
        Some("HEC-a030"),
        None,
        Some(json!({ "video_latency_ms": 80, "audio_latency_ms": 40 })),
    );
    ep["sink"]["downstream"] = kv(json!([]));
    assert_eq!(
        sync_of(ep)["result"],
        json!({ "state": "known", "audio_delay_ms": 40 })
    );
}

#[test]
fn edid_latencies_with_downstream_unknown_or_present_are_estimated() {
    let ep = ac_hdmi(
        "alsa:card0/pcm3p",
        Some("HEC-a030"),
        None,
        Some(json!({ "video_latency_ms": 80, "audio_latency_ms": 40 })),
    );
    assert_eq!(sync_of(ep.clone())["result"]["state"], "estimated");
    let mut with_avr = ep;
    with_avr["sink"]["downstream"] = kv(json!([{ "osd_name": "AVR" }]));
    let s = sync_of(with_avr);
    assert_eq!(
        s["result"],
        json!({ "state": "estimated", "audio_delay_ms": 40 })
    );
}

#[test]
fn no_latency_is_unknown() {
    let ep = ac_hdmi(
        "alsa:card0/pcm3p",
        Some("HEC-a030"),
        None,
        Some(json!({ "physical_address": 8192 })),
    );
    let s = sync_of(ep);
    assert_eq!(
        s["result"],
        json!({ "state": "unknown", "audio_delay_ms": null })
    );
    assert!(
        s["evidence"][1]
            .as_str()
            .unwrap()
            .contains("no video and audio latency")
    );
}

// ---- audio follows the picture ----

/// Found by `tests/every_edit.rs`: i64::MIN overflowed the subtraction.
#[test]
fn a_delay_hdmi_cannot_state_is_not_given() {
    for ms in [i64::MIN, -2, 502, 506, i64::MAX] {
        let s = sync_of(ac_hdmi(
            "alsa:card0/pcm3p",
            None,
            None,
            Some(json!({ "video_latency_ms": ms, "audio_latency_ms": 40 })),
        ));
        assert_eq!(s["result"]["state"], "unknown", "{ms}");
        assert!(s["result"]["audio_delay_ms"].is_null(), "{ms}");
    }
    let s = sync_of(ac_hdmi(
        "alsa:card0/pcm3p",
        None,
        None,
        Some(json!({ "video_latency_ms": 500, "audio_latency_ms": 0 })),
    ));
    assert_eq!(s["result"]["audio_delay_ms"], 500);
}

fn follows(a: &Value, d: Option<&Value>) -> Value {
    let l = run(Some(a), d, None);
    of(&l, "audio_follows_picture")[0].clone()
}

#[test]
fn default_sink_on_the_display_is_to_display() {
    let a = audio(
        vec![ac_hdmi("alsa:card1/pcm3p", Some("SAM-711a"), None, None)],
        Some("alsa:card1/pcm3p"),
    );
    let d = display(vec![dc(
        "card1-DP-2",
        "display_port",
        Some("SAM-711a"),
        (3440, 1440),
    )]);
    let f = follows(&a, Some(&d));
    assert_eq!(f["result"]["state"], "to_display");
    assert_eq!(f["confidence"], "matched");
}

#[test]
fn default_sink_to_another_hdmi_device_warns() {
    let a = audio(
        vec![ac_hdmi("alsa:card0/pcm3p", Some("AVR-0001"), None, None)],
        Some("alsa:card0/pcm3p"),
    );
    let d = display(vec![dc(
        "card1-DP-2",
        "display_port",
        Some("SAM-711a"),
        (3440, 1440),
    )]);
    let f = follows(&a, Some(&d));
    assert_eq!(f["result"]["state"], "other_device");
    assert!(f["evidence"][0].as_str().unwrap().starts_with("warning:"));
}

#[test]
fn default_sink_on_headphones_is_elsewhere() {
    let a = audio(
        vec![ac_plain("alsa:card2/pcm0p", "usb", "hardware")],
        Some("alsa:card2/pcm0p"),
    );
    let d = display(vec![dc(
        "Virtual-1",
        "virtual",
        Some("LNX-1000"),
        (1920, 1080),
    )]);
    assert_eq!(follows(&a, Some(&d))["result"]["state"], "elsewhere");
}

#[test]
fn virtual_node_or_no_server_or_no_display_is_unknown() {
    let d = display(vec![dc(
        "card1-DP-2",
        "display_port",
        Some("SAM-711a"),
        (3440, 1440),
    )]);
    let a = audio(
        vec![ac_plain("node:game_output", "virtual", "virtual")],
        Some("node:game_output"),
    );
    let f = follows(&a, Some(&d));
    assert_eq!(f["result"]["state"], "unknown");
    assert!(f["evidence"][0].as_str().unwrap().contains("virtual node"));
    let none = audio(vec![], None);
    assert_eq!(follows(&none, Some(&d))["result"]["state"], "unknown");
    assert_eq!(follows(&a, None)["evidence"][0], "DisplayCaps was left out");
}

// ---- setups ----

fn setup_of(a: Option<&Value>, d: Option<&Value>, i: Option<&Value>) -> Value {
    let l = run(a, d, i);
    of(&l, "setup")[0].clone()
}

#[test]
fn deck_handheld_matched_on_real_hardware_likely_in_a_vm() {
    let a = audio(
        vec![ac_plain("alsa:card1/pcm0p", "analog", "hardware")],
        None,
    );
    let i = input(&["gamepad"], None);
    let real = display(vec![dc(
        "card0-eDP-1",
        "edp",
        Some("VLV-3003"),
        (1280, 800),
    )]);
    let s = setup_of(Some(&a), Some(&real), Some(&i));
    assert_eq!(
        (s["result"]["name"].as_str(), s["confidence"].as_str()),
        (Some("deck_handheld"), Some("matched"))
    );
    let vm = display(vec![dc(
        "Virtual-1",
        "virtual",
        Some("LNX-1002"),
        (1280, 800),
    )]);
    let s = setup_of(Some(&a), Some(&vm), Some(&i));
    assert_eq!(
        (s["result"]["name"].as_str(), s["confidence"].as_str()),
        (Some("deck_handheld"), Some("likely"))
    );
    assert!(s["evidence"].as_array().unwrap().iter().any(|e| {
        e.as_str()
            .unwrap()
            .starts_with("not seen: the panel is internal")
    }));
}

#[test]
fn deck_docked() {
    let d = display(vec![
        dc("card0-eDP-1", "edp", None, (1280, 800)),
        dc("card0-DP-1", "display_port", Some("SAM-711a"), (3440, 1440)),
    ]);
    let i = input(&["gamepad"], None);
    let s = setup_of(None, Some(&d), Some(&i));
    assert_eq!(
        (s["result"]["name"].as_str(), s["confidence"].as_str()),
        (Some("deck_docked"), Some("matched"))
    );
}

#[test]
fn living_room_likely_without_linked_hdmi_audio() {
    let mut tv = dc("Virtual-1", "virtual", Some("LNX-1003"), (3840, 2160));
    tv["sink"]["link"] = kv(json!({ "max_tmds_character_rate_khz": 600000 }));
    let d = display(vec![tv]);
    let i = input(&["gamepad", "remote"], None);
    let s = setup_of(None, Some(&d), Some(&i));
    assert_eq!(
        (s["result"]["name"].as_str(), s["confidence"].as_str()),
        (Some("living_room"), Some("likely"))
    );
}

#[test]
fn desk_matched() {
    let d = display(vec![dc(
        "Virtual-1",
        "virtual",
        Some("LNX-1000"),
        (1920, 1080),
    )]);
    let i = input(&["keyboard", "mouse"], None);
    let s = setup_of(None, Some(&d), Some(&i));
    assert_eq!(
        (s["result"]["name"].as_str(), s["confidence"].as_str()),
        (Some("desk"), Some("matched"))
    );
}

#[test]
fn no_setup_is_unknown_and_names_missing_parts() {
    let d = display(vec![dc(
        "card1-DP-2",
        "display_port",
        Some("SAM-711a"),
        (3440, 1440),
    )]);
    let s = setup_of(None, Some(&d), None);
    assert_eq!(s["confidence"], "unknown");
    assert_eq!(s["result"]["name"], Value::Null);
    let ev: Vec<&str> = s["evidence"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e.as_str().unwrap())
        .collect();
    assert!(ev.contains(&"InputCaps was left out") && ev.contains(&"AudioCaps was left out"));
}

#[test]
fn linked_display_follows_same_device() {
    let a = audio(
        vec![ac_hdmi("alsa:card1/pcm3p", Some("SAM-711a"), None, None)],
        None,
    );
    let d = display(vec![dc(
        "card1-DP-2",
        "display_port",
        Some("SAM-711a"),
        (3440, 1440),
    )]);
    let p = Parts {
        audio: Some(&a),
        display: Some(&d),
        input: None,
    };
    assert_eq!(
        linked_display(&p, "alsa:card1/pcm3p").as_deref(),
        Some("card1-DP-2")
    );
    assert_eq!(linked_display(&p, "alsa:card9/pcm0p"), None);
}

#[test]
fn every_link_has_the_envelope() {
    let a = audio(
        vec![ac_hdmi("alsa:card1/pcm3p", Some("SAM-711a"), None, None)],
        Some("alsa:card1/pcm3p"),
    );
    let d = display(vec![dc(
        "card1-DP-2",
        "display_port",
        Some("SAM-711a"),
        (3440, 1440),
    )]);
    let i = input(&["keyboard", "mouse"], None);
    for l in run(Some(&a), Some(&d), Some(&i)) {
        assert!(
            l["kind"].is_string() && l["members"].is_array() && l["evidence"].is_array(),
            "{l}"
        );
        assert!(
            ["matched", "likely", "unknown"].contains(&l["confidence"].as_str().unwrap()),
            "{l}"
        );
    }
}

#[test]
fn an_ir_receiver_leaves_a_desk_a_desk() {
    // The av guest's case: a monitor with an HDMI block, keyboards and mice, and the rc-loopback
    // receiver that InputCaps lists as a remote.
    let mut mon = dc("card0-Virtual-1", "virtual", Some("LNX-1000"), (1920, 1080));
    mon["sink"]["link"] = kv(json!({ "max_tmds_character_rate_khz": 340000 }));
    let d = display(vec![mon]);
    let i = input(&["keyboard", "mouse", "remote"], None);
    let s = setup_of(None, Some(&d), Some(&i));
    assert_eq!(
        (s["result"]["name"].as_str(), s["confidence"].as_str()),
        (Some("desk"), Some("likely"))
    );
}

#[test]
fn a_living_room_with_a_keyboard_and_a_pad_is_a_living_room() {
    let mut tv = dc("card0-Virtual-1", "virtual", Some("LNX-1003"), (3840, 2160));
    tv["sink"]["link"] = kv(json!({ "max_tmds_character_rate_khz": 600000 }));
    let d = display(vec![tv]);
    let i = input(&["keyboard", "mouse", "remote", "gamepad"], None);
    let s = setup_of(None, Some(&d), Some(&i));
    assert_eq!(s["result"]["name"], "living_room");
}
