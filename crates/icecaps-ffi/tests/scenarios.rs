// SPDX-License-Identifier: LGPL-2.1-or-later
//! The P3 gate's fixtures: each `tests/scenarios/<name>.expected.json` names a combined fixture
//! (each part a library's fixture: `<package>:<fixture>` from that library's pinned checkout, or a
//! path under this repository) and the links IceCaps must give for it: kind, confidence, members
//! and result, exactly (evidence is printed, not compared). `ICECAPS_BLESS=1` writes the links it
//! got into the file instead, for review.

#![allow(unsafe_code)]

use std::ffi::{CStr, CString};
use std::path::{Path, PathBuf};

use icecaps as ic;
use serde_json::{Value, json};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn checkout(package: &str) -> PathBuf {
    let out = std::process::Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--format-version",
            "1",
            "--filter-platform",
            "x86_64-unknown-linux-gnu",
            "--manifest-path",
        ])
        .arg(root().join("Cargo.toml"))
        .output()
        .expect("cargo metadata");
    let meta: Value = serde_json::from_slice(&out.stdout).expect("metadata json");
    let m = meta["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == package)
        .unwrap();
    Path::new(m["manifest_path"].as_str().unwrap())
        .ancestors()
        .nth(3)
        .unwrap()
        .to_path_buf()
}

fn source(spec: &str) -> PathBuf {
    match spec.split_once(':') {
        Some((pkg, fx)) => checkout(pkg).join("tests/fixtures").join(fx),
        None => root().join(spec),
    }
}

/// kind, confidence, sorted members, result: what the gate compares.
fn key(l: &Value) -> Value {
    let mut m: Vec<String> = l["members"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|x| {
                    format!(
                        "{}:{}",
                        x["part"].as_str().unwrap(),
                        x["id"].as_str().unwrap()
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    m.sort();
    json!({ "kind": l["kind"], "confidence": l["confidence"], "members": m, "result": l.get("result").cloned().unwrap_or(Value::Null) })
}

fn probe(
    dir: &Path,
) -> (
    Vec<Value>,
    *mut ic::IcecapsSnapshot,
    *mut ic::IcecapsContext,
) {
    let d = CString::new(dir.to_str().unwrap()).unwrap();
    let o = CString::new(
        r#"{"audio":{"deadline_ms":0},"display":{"deadline_ms":0},"input":{"deadline_ms":0}}"#,
    )
    .unwrap();
    unsafe {
        let ctx = ic::icecaps_context_new_fixture(d.as_ptr());
        assert!(
            !ctx.is_null(),
            "{}",
            CStr::from_ptr(ic::icecaps_last_error()).to_string_lossy()
        );
        let snap = ic::icecaps_probe(ctx, std::ptr::null(), o.as_ptr());
        assert!(
            !snap.is_null(),
            "{}",
            CStr::from_ptr(ic::icecaps_last_error()).to_string_lossy()
        );
        let j = ic::icecaps_links_json(snap);
        let links: Value = serde_json::from_str(&CStr::from_ptr(j).to_string_lossy()).unwrap();
        ic::icecaps_string_free(j);
        (links.as_array().unwrap().clone(), snap, ctx)
    }
}

fn combined(name: &str, parts: &Value) -> PathBuf {
    let d = std::env::temp_dir().join(format!("icecaps-scenario-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for part in ["audio", "display", "input"] {
        if let Some(spec) = parts[part].as_str() {
            std::os::unix::fs::symlink(source(spec), d.join(part)).unwrap();
        }
    }
    d
}

#[test]
fn every_scenario_gives_its_expected_links() {
    let dir = root().join("tests/scenarios");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".expected.json"))
        .collect();
    files.sort();
    assert!(!files.is_empty());
    let bless = std::env::var_os("ICECAPS_BLESS").is_some();
    let mut bad = vec![];
    for f in files {
        let mut doc: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        let name = doc["name"].as_str().unwrap().to_string();
        let d = combined(&name, &doc["parts"]);
        let (links, snap, ctx) = probe(&d);
        unsafe {
            ic::icecaps_snapshot_free(snap);
            ic::icecaps_context_free(ctx);
        }
        let mut got: Vec<Value> = links.iter().map(key).collect();
        got.sort_by_key(|v| v.to_string());
        println!("== {name}");
        for l in &links {
            println!(
                "  {} {} {} {}",
                l["kind"],
                l["confidence"],
                l["members"],
                l.get("result").unwrap_or(&Value::Null)
            );
            for e in l["evidence"].as_array().unwrap() {
                println!("      - {}", e.as_str().unwrap());
            }
        }
        if bless {
            doc["links"] = Value::Array(got);
            std::fs::write(&f, serde_json::to_string_pretty(&doc).unwrap() + "\n").unwrap();
        } else {
            let mut want: Vec<Value> = doc["links"].as_array().unwrap().clone();
            want.sort_by_key(|v| v.to_string());
            if want != got {
                bad.push(format!(
                    "{name}:\n  want {}\n  got  {}",
                    Value::Array(want),
                    Value::Array(got)
                ));
            }
        }
        let _ = std::fs::remove_dir_all(d);
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn can_play_joins_both_libraries_on_the_htpc() {
    let parts = json!({ "audio": "audiocaps-ffi:htpc", "display": "audiocaps-ffi:htpc" });
    let d = combined("canplay", &parts);
    let (links, snap, ctx) = probe(&d);
    let pair = links
        .iter()
        .find(|l| l["kind"] == "same_device" && l["confidence"] == "matched")
        .expect("a matched pair on the htpc");
    let audio_id = pair["members"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["part"] == "audio")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let a = CString::new(audio_id).unwrap();
    let fmt = CString::new(r#"{"codec":"lpcm","channels":2,"rate_hz":48000}"#).unwrap();
    let content =
        CString::new(r#"{"width":1920,"height":1080,"frame_rate_millihz":60000}"#).unwrap();
    let path = CString::new("alsa_direct").unwrap();
    unsafe {
        let mut reasons: *mut std::ffi::c_char = std::ptr::null_mut();
        let r = ic::icecaps_can_play(
            snap,
            a.as_ptr(),
            std::ptr::null(),
            path.as_ptr(),
            fmt.as_ptr(),
            std::ptr::null(),
            content.as_ptr(),
            &mut reasons,
        );
        assert!(
            (ic::ICECAPS_UNKNOWN..=ic::ICECAPS_YES).contains(&r),
            "{r}: {}",
            CStr::from_ptr(ic::icecaps_last_error()).to_string_lossy()
        );
        let j: Value = serde_json::from_str(&CStr::from_ptr(reasons).to_string_lossy()).unwrap();
        ic::icecaps_string_free(reasons);
        assert!(
            j["audio"]["answer"].is_string() && j["display"]["answer"].is_string(),
            "{j}"
        );
        assert_eq!(j["display_id"], pair["members"][0]["id"]);
        // Bad arguments come back as errors.
        let r = ic::icecaps_can_play(
            snap,
            std::ptr::null(),
            std::ptr::null(),
            path.as_ptr(),
            fmt.as_ptr(),
            std::ptr::null(),
            content.as_ptr(),
            std::ptr::null_mut(),
        );
        assert_eq!(r, ic::ICECAPS_ERROR);
        let nope = CString::new("alsa:card9/pcm9p").unwrap();
        let r = ic::icecaps_can_play(
            snap,
            nope.as_ptr(),
            std::ptr::null(),
            path.as_ptr(),
            fmt.as_ptr(),
            std::ptr::null(),
            content.as_ptr(),
            std::ptr::null_mut(),
        );
        assert_eq!(r, ic::ICECAPS_ERROR);
        ic::icecaps_snapshot_free(snap);
        ic::icecaps_context_free(ctx);
    }
    let _ = std::fs::remove_dir_all(d);
}

/// The two TVs of `two-same-model`, both with the filler serial `01 01 01 01` (built as AudioCaps'
/// own test does): every sink key is then the same, serial hash included, and still names no TV.
#[test]
fn a_filler_serial_joins_no_output_to_a_display() {
    let base = std::env::temp_dir().join(format!("icecaps-filler-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let tvs = base.join("tvs");
    let copied = std::process::Command::new("cp")
        .arg("-a")
        .arg(source("audiocaps-ffi:synthetic-hdmi-two-same-model"))
        .arg(&tvs)
        .status()
        .unwrap();
    assert!(copied.success());
    for c in ["card0-HDMI-A-1", "card0-HDMI-A-2"] {
        let p = tvs.join(format!("root/sys/class/drm/{c}/edid"));
        let mut e = std::fs::read(&p).unwrap();
        e[12..16].fill(1);
        e[127] = 0;
        e[127] = e[..128].iter().fold(0u8, |a, b| a.wrapping_sub(*b));
        std::fs::write(&p, e).unwrap();
    }
    let d = base.join("combined");
    std::fs::create_dir_all(&d).unwrap();
    for part in ["audio", "display"] {
        std::os::unix::fs::symlink(&tvs, d.join(part)).unwrap();
    }
    let (links, snap, ctx) = probe(&d);
    let same: Vec<&Value> = links
        .iter()
        .filter(|l| l["kind"] == "same_device")
        .collect();
    assert_eq!(same.len(), 4, "{same:?}");
    for l in &same {
        assert_eq!(l["confidence"], "unknown", "{l}");
        assert_eq!(l["members"].as_array().unwrap().len(), 1, "{l}");
        assert!(
            l["evidence"].to_string().contains("can't tell which"),
            "{l}"
        );
    }
    // The case under test: the keys really are equal and carry a serial hash.
    let text = same[0]["evidence"].to_string();
    assert!(text.contains("HEC-a030-"), "{text}");
    unsafe {
        ic::icecaps_snapshot_free(snap);
        ic::icecaps_context_free(ctx);
    }
    let _ = std::fs::remove_dir_all(base);
}
