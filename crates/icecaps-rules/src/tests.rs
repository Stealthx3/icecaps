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
    let cec = json!([{ "node": "cec0", "physical_address": "2.0.0.0", "devices": [
        { "logical": { "address": 0, "device_type": "tv" }, "physical_address": "0.0.0.0", "osd_name": "TV A" },
        { "logical": { "address": 5, "device_type": "audio_system" }, "physical_address": "1.0.0.0", "osd_name": "AVR" }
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
        Some(json!([{ "node": "cec0", "physical_address": "1.0.0.0", "devices": [] }])),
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
    assert_eq!(paths::physical_address(&json!("2.1.0.0")), Some(0x2100)); // pii-scan: allow (CEC physical address, not an IP)
    assert_eq!(paths::physical_address(&json!("f.f.f.f")), Some(0xFFFF));
    assert_eq!(paths::physical_address(&json!("1.0.0")), None);
    assert_eq!(paths::parent(0x2100), Some(0x2000));
    assert_eq!(paths::parent(0x2000), Some(0));
    assert_eq!(paths::parent(0), None);
    assert_eq!(paths::dotted(0x2100), "2.1.0.0"); // pii-scan: allow (CEC physical address, not an IP)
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
