// SPDX-License-Identifier: LGPL-2.1-or-later
//! The combined scope and options (`icecaps_probe`'s two JSON arguments): one object with a section
//! per library, split here into what each library gets, and CEC kept to one library per probe.
//! Pure functions, so they can be fuzzed (`fuzz/fuzz_targets/sections.rs`).

use serde_json::{Value, json};

/// The sections, one per library: AudioCaps, DisplayCaps, InputCaps.
pub const PARTS: [&str; 3] = ["audio", "display", "input"];

/// One library's section: `None` leaves the library out of this probe, `Some(None)` means the
/// library's default (NULL), `Some(Some(json))` is passed on. The text never holds a NUL byte:
/// JSON writes one as `\u0000`.
pub type Section = Option<Option<String>>;

/// Splits `{"audio": …, "display": …, "input": …}` (`None`: `{}`) into the three sections. `what`
/// names the argument in errors.
///
/// # Errors
/// When the text isn't JSON, isn't an object, or has a section of another name.
pub fn split(what: &str, json: Option<&str>) -> Result<[Section; 3], String> {
    let doc: Value = match json {
        None => Value::Object(Default::default()),
        Some(s) => serde_json::from_str(s).map_err(|e| format!("{what}: {e}"))?,
    };
    let Value::Object(map) = doc else {
        return Err(format!(
            "{what}: want an object with \"audio\", \"display\" and \"input\" sections"
        ));
    };
    if let Some(k) = map.keys().find(|k| !PARTS.contains(&k.as_str())) {
        return Err(format!(
            "{what}: unknown section \"{k}\" (want audio, display, input)"
        ));
    }
    Ok(PARTS.map(|part| match map.get(part) {
        None | Some(Value::Null) | Some(Value::Bool(true)) => Some(None),
        Some(Value::Bool(false)) => None,
        Some(v) => Some(Some(v.to_string())),
    }))
}

/// The order in which IceCaps keeps CEC when several sections turn it on (indexes into
/// [`PARTS`]): InputCaps first (it finds adapters through the system root, so it also works from a
/// fixture, and its adapters and devices feed the same-device check), then AudioCaps (the devices
/// behind a sink, for audio-video sync), then DisplayCaps.
const CEC_ORDER: [usize; 3] = [2, 0, 1];

/// The section as JSON when it turns CEC on.
fn with_cec(s: &Section) -> Option<Value> {
    let v: Value = serde_json::from_str(s.as_ref()?.as_ref()?).ok()?;
    (v.get("cec") == Some(&Value::Bool(true))).then_some(v)
}

/// CEC on in at most one library per probe (refinement C-22): the libraries share no lock, and
/// two of them scanning one adapter at once could disturb each other's queries (a probe can go
/// on past its deadline). When more than one options section has `"cec": true`, IceCaps keeps it
/// in the first library of the order above and sets it to `false` in the others. Returns the
/// combined snapshot's `cec` object: `{"library": <part or null>, "turned_off": [<parts>]}`.
pub fn keep_one_cec(opts: &mut [Section; 3]) -> Value {
    let asked: Vec<usize> = CEC_ORDER
        .into_iter()
        .filter(|&i| with_cec(&opts[i]).is_some())
        .collect();
    for &i in asked.iter().skip(1) {
        if let Some(mut v) = with_cec(&opts[i]) {
            v["cec"] = Value::Bool(false);
            opts[i] = Some(Some(v.to_string()));
        }
    }
    let mut off: Vec<usize> = asked.iter().skip(1).copied().collect();
    off.sort_unstable();
    json!({
        "library": asked.first().map(|&i| PARTS[i]),
        "turned_off": off.into_iter().map(|i| PARTS[i]).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_split_or_say_why_not() {
        assert_eq!(
            split("scope", None),
            Ok([Some(None), Some(None), Some(None)])
        );
        let s = split(
            "scope",
            Some(r#"{"audio":{"a":"\u0000"},"display":null,"input":false}"#),
        );
        let s = s.unwrap();
        assert_eq!(s[0], Some(Some(r#"{"a":"\u0000"}"#.to_string())));
        assert_eq!((&s[1], &s[2]), (&Some(None), &None));
        assert!(!s[0].as_ref().unwrap().as_ref().unwrap().contains('\0'));
        for bad in ["", "[]", "{\"video\":{}}", "{\"audio\":"] {
            let e = split("options", Some(bad)).unwrap_err();
            assert!(e.starts_with("options: "), "{e}");
        }
    }

    #[test]
    fn cec_stays_with_one_library_and_nothing_else_changes() {
        let all = r#"{"audio":{"cec":true,"x":1},"display":{"cec":true},"input":{"cec":"true"}}"#;
        let mut o = split("options", Some(all)).unwrap();
        // "true" as text isn't a request; the library itself refuses it.
        assert_eq!(
            keep_one_cec(&mut o),
            json!({ "library": "audio", "turned_off": ["display"] })
        );
        assert_eq!(o[0], Some(Some(r#"{"cec":true,"x":1}"#.to_string())));
        assert_eq!(o[1], Some(Some(r#"{"cec":false}"#.to_string())));
    }
}
