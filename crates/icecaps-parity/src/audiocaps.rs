// SPDX-License-Identifier: LGPL-2.1-or-later
//! AudioCaps 1.1.3's answers: `audiocaps_parse::edid::parse_edid` for the EDID itself, and the sink
//! key exactly as AudioCaps' snapshot reports it. AudioCaps derives the key inside its snapshot
//! assembly (from the ELD's manufacturer and product and the EDID's serial), with no public
//! function for it, so each vector is replayed through AudioCaps' own `synthetic-hdmi-earc-cec`
//! fixture: its EDID file is replaced by the vector and the ELD's manufacturer and product bytes
//! are set from the vector, as the kernel's `drm_edid_to_eld` copies them. This is what DisplayCaps'
//! `scripts/parity-audiocaps.sh` did with the AudioCaps 1.0.0 binary, done in process.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use audiocaps_backends::SystemRoot;
use audiocaps_model::ProbeScope;
use audiocaps_parse::edid::{EdidError, parse_edid};
use serde_json::Value;

const EDID_REL: &str =
    "root/sys/devices/pci0000:00/0000:00:01.0/0000:01:00.0/drm/card0/card0-HDMI-A-1/edid";
const ENDPOINT: &str = "alsa:card0/pcm3p";

/// AudioCaps' `synthetic-hdmi-earc-cec` fixture in the pinned checkout cargo fetched.
fn template() -> Result<&'static Path, String> {
    static DIR: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    DIR.get_or_init(|| {
        let ws = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
        let out = std::process::Command::new(env!("CARGO"))
            .args([
                "metadata",
                "--format-version",
                "1",
                "--filter-platform",
                "x86_64-unknown-linux-gnu",
                "--manifest-path",
            ])
            .arg(&ws)
            .output()
            .map_err(|e| format!("cargo metadata: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "cargo metadata: {}",
                String::from_utf8_lossy(&out.stderr)
            ));
        }
        let meta: Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
        let manifest = meta["packages"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["name"] == "audiocaps-backends")
            .and_then(|p| p["manifest_path"].as_str())
            .ok_or("audiocaps-backends not in cargo metadata")?;
        // <checkout>/crates/audiocaps-backends/Cargo.toml → <checkout>
        let dir = Path::new(manifest)
            .ancestors()
            .nth(3)
            .ok_or("odd manifest path")?
            .join("tests/fixtures/synthetic-hdmi-earc-cec");
        dir.is_dir()
            .then_some(dir.clone())
            .ok_or(format!("{} is missing", dir.display()))
    })
    .as_deref()
    .map_err(Clone::clone)
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let (src, dst) = (entry.path(), to.join(entry.file_name()));
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            std::os::unix::fs::symlink(std::fs::read_link(&src)?, &dst)?;
        } else if kind.is_dir() {
            copy_tree(&src, &dst)?;
        } else {
            std::fs::copy(&src, &dst)?;
        }
    }
    Ok(())
}

/// The sink key AudioCaps' snapshot reports for an HDMI sink with this EDID.
pub fn sink_key(name: &str, raw: &[u8]) -> Result<Option<String>, String> {
    let work = std::env::temp_dir().join(format!("icecaps-parity-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    let result = (|| {
        copy_tree(template()?, &work).map_err(|e| format!("copy fixture: {e}"))?;
        std::fs::write(work.join(EDID_REL), raw).map_err(|e| e.to_string())?;
        let alsa = work.join("commands/alsa.json");
        let mut doc: Value =
            serde_json::from_slice(&std::fs::read(&alsa).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        let eld = doc["cards"][0]["controls"]
            .as_array_mut()
            .and_then(|c| c.iter_mut().find(|c| c["name"] == "ELD"))
            .ok_or("template has no ELD control")?;
        for i in 0..4 {
            eld["values"][16 + i] = Value::from(raw[8 + i]);
        }
        std::fs::write(&alsa, serde_json::to_vec(&doc).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        let root = SystemRoot::fixture(&work).map_err(|e| e.to_string())?;
        let snap = audiocaps_backends::probe(&root, &ProbeScope::everything());
        let snap = serde_json::to_value(&snap).map_err(|e| e.to_string())?;
        let ep = snap["endpoints"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|e| e["id"] == ENDPOINT)
            .ok_or(format!("replay has no endpoint {ENDPOINT}"))?;
        let key = &ep["sink"]["identity"]["sink_key"];
        Ok(match key["state"].as_str() {
            Some("known") => key["value"].as_str().map(str::to_string),
            _ => None,
        })
    })();
    let _ = std::fs::remove_dir_all(&work);
    result
}

/// The facts AudioCaps reports for one vector.
pub fn facts(name: &str, raw: &[u8]) -> Result<Value, String> {
    let e = match parse_edid(raw) {
        Ok(e) => e,
        Err(EdidError::Empty) => return Ok(crate::facts::error(name, "empty")),
        Err(EdidError::TooShort(_)) => return Ok(crate::facts::error(name, "too_short")),
        Err(EdidError::BadHeader) => return Ok(crate::facts::error(name, "bad_header")),
    };
    let key = sink_key(name, raw)?;
    // AudioCaps decodes CTA blocks and lists every other extension block's tag.
    let mut tags: Vec<u8> = vec![0x02; e.cta.len()];
    tags.extend(&e.other_extensions);
    Ok(edid_facts!(
        name,
        raw,
        e,
        audiocaps_parse::edid::Latency,
        tags,
        key
    ))
}
