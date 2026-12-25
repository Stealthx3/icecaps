// SPDX-License-Identifier: LGPL-2.1-or-later
//! IceCaps' shared EDID parity vectors, run through both copies of AudioCaps' EDID parser.
//!
//! `parity/` holds the vectors (`edid/*.bin`), the expected answers (`expected/*.json`, written by
//! the independent reference decoder `tools/parity/edid_facts.py`) and `known-differences.tsv`.
//! [`audiocaps::facts`] and [`displaycaps::facts`] turn each library's own parse of a vector into
//! the same facts document ([`SCHEMA`]); [`run`] compares both with the expected answers. A
//! difference passes the gate only when `known-differences.tsv` names the bug filed for it.

#[macro_use]
mod facts;
pub mod audiocaps;
pub mod displaycaps;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// Facts schema id, as in `parity/schema/icecaps-parity-edid-facts-v1.json`.
pub const SCHEMA: &str = "icecaps-parity-edid-facts-v1";

/// The libraries under test.
pub const LIBRARIES: [&str; 2] = ["audiocaps", "displaycaps"];

/// One field where a library's answer differs from the expected one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    /// Vector name.
    pub vector: String,
    /// `audiocaps` or `displaycaps`.
    pub library: String,
    /// JSON path of the field, e.g. `/hdmi/audio_latency`.
    pub field: String,
    /// The expected value (JSON), or `(absent)`.
    pub expected: String,
    /// The library's value (JSON), or `(absent)`.
    pub got: String,
    /// The filed bug, when `known-differences.tsv` lists this difference.
    pub bug: Option<String>,
}

/// The result of running every vector.
#[derive(Debug, Clone, Default)]
pub struct Report {
    /// Vector names, in manifest order.
    pub vectors: Vec<String>,
    /// Every difference found, known or not.
    pub differences: Vec<Difference>,
    /// Entries of `known-differences.tsv` that no longer occur (fixed: remove them).
    pub stale: Vec<String>,
}

impl Report {
    /// Differences with no filed bug: these fail the gate.
    pub fn unexplained(&self) -> impl Iterator<Item = &Difference> {
        self.differences.iter().filter(|d| d.bug.is_none())
    }

    /// Whether the gate passes: every difference is a filed bug and nothing is stale.
    pub fn passes(&self) -> bool {
        self.unexplained().next().is_none() && self.stale.is_empty()
    }
}

/// The `parity/` folder of this repository.
pub fn default_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../parity")
}

/// Compares `got` with `expected`, appending a [`Difference`] per differing leaf.
fn diff(
    path: &str,
    expected: Option<&Value>,
    got: Option<&Value>,
    out: &mut Vec<(String, String, String)>,
) {
    match (expected, got) {
        (Some(Value::Object(e)), Some(Value::Object(g))) => {
            let mut keys: Vec<&String> = e.keys().chain(g.keys()).collect();
            keys.sort();
            keys.dedup();
            for k in keys {
                diff(&format!("{path}/{k}"), e.get(k), g.get(k), out);
            }
        }
        (Some(Value::Array(e)), Some(Value::Array(g))) if e.len() == g.len() => {
            for (i, (a, b)) in e.iter().zip(g).enumerate() {
                diff(&format!("{path}/{i}"), Some(a), Some(b), out);
            }
        }
        (e, g) if e != g => {
            let show = |v: Option<&Value>| v.map_or("(absent)".to_string(), Value::to_string);
            out.push((path.to_string(), show(e), show(g)));
        }
        _ => {}
    }
}

/// `known-differences.tsv`: (vector, library, field) → bug reference.
fn known(dir: &Path) -> Result<BTreeMap<(String, String, String), String>, String> {
    let path = dir.join("known-differences.tsv");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut map = BTreeMap::new();
    for (n, line) in text.lines().enumerate() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 4 || cols[3].trim().is_empty() {
            return Err(format!(
                "known-differences.tsv line {}: want vector, library, field, bug[, note]",
                n + 1
            ));
        }
        map.insert(
            (cols[0].into(), cols[1].into(), cols[2].into()),
            cols[3].trim().to_string(),
        );
    }
    Ok(map)
}

/// The facts one library reports for `raw`.
pub fn library_facts(library: &str, name: &str, raw: &[u8]) -> Result<Value, String> {
    match library {
        "audiocaps" => audiocaps::facts(name, raw),
        "displaycaps" => Ok(displaycaps::facts(name, raw)),
        other => Err(format!("unknown library {other}")),
    }
}

/// Runs every vector in `dir` through both libraries.
pub fn run(dir: &Path) -> Result<Report, String> {
    let read = |p: PathBuf| std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()));
    let manifest: Value =
        serde_json::from_slice(&read(dir.join("manifest.json"))?).map_err(|e| e.to_string())?;
    if manifest["schema"] != SCHEMA {
        return Err(format!(
            "manifest schema is {}, want {SCHEMA}",
            manifest["schema"]
        ));
    }
    let mut known = known(dir)?;
    let mut report = Report::default();
    for v in manifest["vectors"]
        .as_array()
        .ok_or("manifest has no vectors")?
    {
        let name = v["name"].as_str().ok_or("vector without a name")?;
        let raw = read(dir.join(v["edid"].as_str().ok_or("vector without edid")?))?;
        let expected: Value = serde_json::from_slice(&read(
            dir.join(v["expected"].as_str().ok_or("vector without expected")?),
        )?)
        .map_err(|e| format!("{name}: {e}"))?;
        report.vectors.push(name.to_string());
        for lib in LIBRARIES {
            let got = library_facts(lib, name, &raw).map_err(|e| format!("{name}/{lib}: {e}"))?;
            let mut out = vec![];
            diff("", Some(&expected), Some(&got), &mut out);
            for (field, e, g) in out {
                let bug = known.remove(&(name.to_string(), lib.to_string(), field.clone()));
                report.differences.push(Difference {
                    vector: name.into(),
                    library: lib.into(),
                    field,
                    expected: e,
                    got: g,
                    bug,
                });
            }
        }
    }
    report.stale = known
        .into_keys()
        .map(|(v, l, f)| format!("{v}\t{l}\t{f}"))
        .collect();
    Ok(report)
}
