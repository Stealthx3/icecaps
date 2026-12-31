// SPDX-License-Identifier: LGPL-2.1-or-later
//! The bundle through its C ABI: pass-through over every fixture of every library (byte-identical
//! JSON to probing the library directly), the combined snapshot, scope sections, errors and the
//! pinned versions.

#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char};
use std::path::{Path, PathBuf};

use icecaps as ic;
use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The checkout cargo uses for a package (to reach its committed fixtures).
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
    let manifest = meta["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == package)
        .and_then(|p| p["manifest_path"].as_str())
        .unwrap_or_else(|| panic!("{package} not in cargo metadata"))
        .to_string();
    Path::new(&manifest)
        .ancestors()
        .nth(3)
        .unwrap()
        .to_path_buf()
}

/// Every fixture directory of a library (the folders under tests/fixtures/ with a `root/`).
fn fixtures(package: &str) -> Vec<PathBuf> {
    let dir = checkout(package).join("tests/fixtures");
    let mut v: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("root").is_dir())
        .collect();
    v.sort();
    assert!(!v.is_empty(), "{package} has fixtures");
    v
}

unsafe fn take(p: *mut c_char, free: unsafe extern "C" fn(*mut c_char)) -> String {
    assert!(!p.is_null());
    let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
    unsafe { free(p) };
    s
}

fn err() -> String {
    unsafe { CStr::from_ptr(ic::icecaps_last_error()) }
        .to_string_lossy()
        .into_owned()
}

/// A combined fixture holding one library's fixture as `part` (a symlink).
fn combined(part: &str, fixture: &Path, tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("icecaps-test-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::os::unix::fs::symlink(fixture, d.join(part)).unwrap();
    d
}

/// Probes `dir` through IceCaps with the options `{"<part>": {"deadline_ms": 0}}` and returns the
/// combined JSON text.
fn bundle_json(dir: &Path, scope: Option<&str>, options: Option<&str>) -> Result<String, String> {
    let d = CString::new(dir.to_str().unwrap()).unwrap();
    let s = scope.map(|s| CString::new(s).unwrap());
    let o = options.map(|s| CString::new(s).unwrap());
    let p = |c: &Option<CString>| c.as_ref().map_or(std::ptr::null(), |c| c.as_ptr());
    unsafe {
        let ctx = ic::icecaps_context_new_fixture(d.as_ptr());
        if ctx.is_null() {
            return Err(err());
        }
        let snap = ic::icecaps_probe(ctx, p(&s), p(&o));
        if snap.is_null() {
            ic::icecaps_context_free(ctx);
            return Err(err());
        }
        let j = take(ic::icecaps_snapshot_json(snap), ic::icecaps_string_free);
        ic::icecaps_snapshot_free(snap);
        ic::icecaps_context_free(ctx);
        Ok(j)
    }
}

/// The part's exact bytes inside the combined JSON (it is embedded verbatim between
/// `"<part>":` and the next part's key).
fn embedded<'a>(json: &'a str, part: &str) -> &'a str {
    let next = match part {
        "audio" => ",\"display\":",
        "display" => ",\"input\":",
        _ => ",\"links\":",
    };
    let start = json.find(&format!(",\"{part}\":")).unwrap() + part.len() + 4;
    let end = json[start..].find(next).unwrap() + start;
    &json[start..end]
}

const OPTS: &str = "{\"deadline_ms\":0}";

#[test]
fn audiocaps_fixtures_pass_through_byte_for_byte() {
    for fx in fixtures("audiocaps-ffi") {
        let direct = unsafe {
            let d = CString::new(fx.to_str().unwrap()).unwrap();
            let ctx = audiocaps::ac_context_new_fixture(d.as_ptr());
            assert!(!ctx.is_null(), "{}", fx.display());
            let o = CString::new(OPTS).unwrap();
            let s = audiocaps::ac_probe(ctx, std::ptr::null(), o.as_ptr());
            let j = take(audiocaps::ac_snapshot_json(s), audiocaps::ac_string_free);
            audiocaps::ac_snapshot_free(s);
            audiocaps::ac_context_free(ctx);
            j
        };
        let dir = combined("audio", &fx, "a");
        let via = bundle_json(&dir, None, Some(&format!("{{\"audio\":{OPTS}}}"))).unwrap();
        assert_eq!(embedded(&via, "audio"), direct, "{}", fx.display());
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn displaycaps_fixtures_pass_through_byte_for_byte() {
    for fx in fixtures("displaycaps-ffi") {
        let direct = unsafe {
            let d = CString::new(fx.to_str().unwrap()).unwrap();
            let ctx = displaycaps::dc_context_new_fixture(d.as_ptr());
            assert!(!ctx.is_null(), "{}", fx.display());
            let o = CString::new(OPTS).unwrap();
            let s = displaycaps::dc_probe(ctx, std::ptr::null(), o.as_ptr());
            let j = take(
                displaycaps::dc_snapshot_json(s),
                displaycaps::dc_string_free,
            );
            displaycaps::dc_snapshot_free(s);
            displaycaps::dc_context_free(ctx);
            j
        };
        let dir = combined("display", &fx, "d");
        let via = bundle_json(&dir, None, Some(&format!("{{\"display\":{OPTS}}}"))).unwrap();
        assert_eq!(embedded(&via, "display"), direct, "{}", fx.display());
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn inputcaps_fixtures_pass_through_byte_for_byte() {
    for fx in fixtures("inputcaps-ffi") {
        let direct = unsafe {
            let d = CString::new(fx.to_str().unwrap()).unwrap();
            let ctx = inputcaps::inc_context_new_fixture(d.as_ptr());
            assert!(!ctx.is_null(), "{}", fx.display());
            let o = CString::new(OPTS).unwrap();
            let s = inputcaps::inc_probe(ctx, std::ptr::null(), o.as_ptr());
            let j = take(inputcaps::inc_snapshot_json(s), inputcaps::inc_string_free);
            inputcaps::inc_snapshot_free(s);
            inputcaps::inc_context_free(ctx);
            j
        };
        let dir = combined("input", &fx, "i");
        let via = bundle_json(&dir, None, Some(&format!("{{\"input\":{OPTS}}}"))).unwrap();
        assert_eq!(embedded(&via, "input"), direct, "{}", fx.display());
        let _ = std::fs::remove_dir_all(dir);
    }
}

fn all_three(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("icecaps-test-{}-all-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let link = |part: &str, pkg: &str, fx: &str| {
        std::os::unix::fs::symlink(checkout(pkg).join("tests/fixtures").join(fx), d.join(part))
            .unwrap()
    };
    link("audio", "audiocaps-ffi", "htpc");
    link("display", "displaycaps-ffi", "workstation");
    link("input", "inputcaps-ffi", "lab-sim");
    d
}

#[test]
fn combined_snapshot_shape() {
    let dir = all_three("shape");
    let opts = format!("{{\"audio\":{OPTS},\"display\":{OPTS},\"input\":{OPTS}}}");
    let j: Value = serde_json::from_str(&bundle_json(&dir, None, Some(&opts)).unwrap()).unwrap();
    assert_eq!(j["schema"], "icecaps-snapshot-v1");
    assert_eq!(j["generation"], 1);
    assert!(
        j["links"]
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l["kind"] == "setup")
    );
    for (name, version) in ic::LIBRARIES {
        assert_eq!(j["libraries"][name]["version"], version);
        assert_eq!(j["libraries"][name]["abi"], 1);
    }
    for part in ["audio", "display", "input"] {
        assert!(j[part].is_object(), "{part}");
    }
    // The schema's top-level keys, exactly.
    let schema: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("schema/icecaps-snapshot-v1.schema.json")).unwrap(),
    )
    .unwrap();
    let mut want: Vec<&str> = schema["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let mut have: Vec<&str> = j.as_object().unwrap().keys().map(String::as_str).collect();
    want.sort();
    have.sort();
    assert_eq!(have, want);
    // false leaves a library out of the probe; a missing fixture part is null.
    let j: Value =
        serde_json::from_str(&bundle_json(&dir, Some("{\"input\":false}"), Some(&opts)).unwrap())
            .unwrap();
    assert!(j["input"].is_null() && j["audio"].is_object());
    let only = combined(
        "display",
        &checkout("displaycaps-ffi").join("tests/fixtures/workstation"),
        "o",
    );
    let j: Value = serde_json::from_str(&bundle_json(&only, None, None).unwrap()).unwrap();
    assert!(j["audio"].is_null() && j["input"].is_null() && j["display"].is_object());
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(only);
}

#[test]
fn cec_runs_in_one_library_per_probe() {
    let dir = all_three("cec");
    let with = |cec: [bool; 3]| {
        format!(
            "{{\"audio\":{{\"deadline_ms\":0,\"redact\":false,\"cec\":{}}},\"display\":{{\"deadline_ms\":0,\"redact\":false,\"cec\":{}}},\"input\":{{\"deadline_ms\":0,\"redact\":false,\"cec\":{}}}}}",
            cec[0], cec[1], cec[2]
        )
    };
    let probe = |scope: Option<&str>, opts: &str| -> Value {
        serde_json::from_str(&bundle_json(&dir, scope, Some(opts)).unwrap()).unwrap()
    };
    // All three ask: InputCaps keeps it, and its CEC adapters are read from the fixture.
    let j = probe(None, &with([true, true, true]));
    assert_eq!(
        j["cec"],
        serde_json::json!({ "library": "input", "turned_off": ["audio", "display"] })
    );
    assert_eq!(j["input"]["remotes"]["cec"]["state"], "known");
    // InputCaps left out: AudioCaps keeps it.
    let j = probe(Some("{\"input\":false}"), &with([true, true, true]));
    assert_eq!(
        j["cec"],
        serde_json::json!({ "library": "audio", "turned_off": ["display"] })
    );
    // One asks: nothing changes.
    let j = probe(None, &with([false, true, false]));
    assert_eq!(
        j["cec"],
        serde_json::json!({ "library": "display", "turned_off": [] })
    );
    // None asks.
    let j = probe(None, &with([false, false, false]));
    assert_eq!(
        j["cec"],
        serde_json::json!({ "library": null, "turned_off": [] })
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn parts_are_the_libraries_handles() {
    let dir = all_three("handles");
    let d = CString::new(dir.to_str().unwrap()).unwrap();
    unsafe {
        let ctx = ic::icecaps_context_new_fixture(d.as_ptr());
        let s1 = ic::icecaps_probe(ctx, std::ptr::null(), std::ptr::null());
        let s2 = ic::icecaps_probe(ctx, std::ptr::null(), std::ptr::null());
        assert_eq!(ic::icecaps_snapshot_generation(s1), 1);
        assert_eq!(ic::icecaps_snapshot_generation(s2), 2);
        let a = ic::icecaps_audio(s2);
        assert!(!a.is_null() && audiocaps::ac_snapshot_endpoint_count(a) > 0);
        assert!(!ic::icecaps_display(s2).is_null());
        assert!(!ic::icecaps_input(s2).is_null());
        let links: Value =
            serde_json::from_str(&take(ic::icecaps_links_json(s2), ic::icecaps_string_free))
                .unwrap();
        assert!(
            links
                .as_array()
                .unwrap()
                .iter()
                .any(|l| l["kind"] == "setup")
        );
        // A clone outlives the bundle snapshot.
        let keep = audiocaps::ac_snapshot_clone(a);
        ic::icecaps_snapshot_free(s1);
        ic::icecaps_snapshot_free(s2);
        ic::icecaps_context_free(ctx);
        assert!(audiocaps::ac_snapshot_endpoint_count(keep) > 0);
        audiocaps::ac_snapshot_free(keep);
        ic::icecaps_snapshot_free(std::ptr::null_mut());
        ic::icecaps_context_free(std::ptr::null_mut());
        ic::icecaps_string_free(std::ptr::null_mut());
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn errors_name_the_library() {
    let dir = all_three("errors");
    assert!(
        bundle_json(Path::new("/nonexistent"), None, None)
            .unwrap_err()
            .contains("no audio, display or input")
    );
    assert!(
        bundle_json(&dir, Some("[1]"), None)
            .unwrap_err()
            .starts_with("scope:")
    );
    assert!(
        bundle_json(&dir, Some("{\"video\":{}}"), None)
            .unwrap_err()
            .contains("unknown section")
    );
    let e = bundle_json(&dir, None, Some("{\"audio\":{\"nope\":1}}")).unwrap_err();
    assert!(e.starts_with("audiocaps: "), "{e}");
    let e = bundle_json(&dir, Some("{\"display\":{\"layers\":\"some\"}}"), None).unwrap_err();
    assert!(e.starts_with("displaycaps: "), "{e}");
    unsafe {
        assert!(
            ic::icecaps_probe(std::ptr::null_mut(), std::ptr::null(), std::ptr::null()).is_null()
        );
        assert_eq!(err(), "ctx is NULL");
        assert_eq!(ic::icecaps_abi_version(), 1);
        assert_eq!(
            CStr::from_ptr(ic::icecaps_schema_version())
                .to_str()
                .unwrap(),
            "icecaps-snapshot-v1"
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn pinned_versions_match_cargo_lock() {
    let lock = std::fs::read_to_string(root().join("Cargo.lock")).unwrap();
    for (name, version) in ic::LIBRARIES {
        let entry = format!("name = \"{name}-ffi\"\nversion = \"{version}\"");
        assert!(lock.contains(&entry), "Cargo.lock has {name}-ffi {version}");
    }
}
