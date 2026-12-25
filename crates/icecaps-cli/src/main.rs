// SPDX-License-Identifier: LGPL-2.1-or-later
//! `icecaps`: prints the combined report of AudioCaps, DisplayCaps and InputCaps.
//!
//! ```text
//! icecaps probe [--scope JSON] [--options JSON]   the running system
//! icecaps replay DIR [--scope JSON] [--options JSON]
//!                                                 a combined fixture (DIR/audio, DIR/display, DIR/input)
//! icecaps --version                               IceCaps' version and the three libraries'
//! ```
//!
//! It calls IceCaps' own C ABI, as an app would, so it shows exactly what apps get.

#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char};

use icecaps as ic;

const USAGE: &str = "usage: icecaps probe [--scope JSON] [--options JSON]
       icecaps replay DIR [--scope JSON] [--options JSON]
       icecaps --version";

fn last_error() -> String {
    // SAFETY: IceCaps' thread-local error string.
    unsafe { CStr::from_ptr(ic::icecaps_last_error()) }
        .to_string_lossy()
        .into_owned()
}

fn run(
    fixture: Option<&str>,
    scope: Option<&str>,
    options: Option<&str>,
) -> Result<String, String> {
    let ctx = match fixture {
        None => ic::icecaps_context_new(),
        Some(d) => {
            let d = CString::new(d).map_err(|e| e.to_string())?;
            // SAFETY: a valid C string.
            unsafe { ic::icecaps_context_new_fixture(d.as_ptr()) }
        }
    };
    if ctx.is_null() {
        return Err(format!("context: {}", last_error()));
    }
    let c = |s: Option<&str>| s.map(CString::new).transpose().map_err(|e| e.to_string());
    let (scope, options) = (c(scope)?, c(options)?);
    let p = |s: &Option<CString>| s.as_ref().map_or(std::ptr::null(), |c| c.as_ptr());
    // SAFETY: valid context and C strings; everything is freed once below.
    unsafe {
        let snap = ic::icecaps_probe(ctx, p(&scope), p(&options));
        if snap.is_null() {
            ic::icecaps_context_free(ctx);
            return Err(format!("probe: {}", last_error()));
        }
        let j: *mut c_char = ic::icecaps_snapshot_json(snap);
        let out = CStr::from_ptr(j).to_string_lossy().into_owned();
        ic::icecaps_string_free(j);
        ic::icecaps_snapshot_free(snap);
        ic::icecaps_context_free(ctx);
        Ok(out)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut rest = args.iter().map(String::as_str);
    let cmd = rest.next();
    let mut dir = None;
    let (mut scope, mut options) = (None, None);
    if cmd == Some("replay") {
        dir = rest.next();
        if dir.is_none() {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
    while let Some(a) = rest.next() {
        match a {
            "--scope" => scope = rest.next(),
            "--options" => options = rest.next(),
            _ => {
                eprintln!("{USAGE}");
                std::process::exit(2);
            }
        }
    }
    match cmd {
        Some("--version" | "-V") => {
            println!(
                "icecaps {} (snapshot schema {}, abi {})",
                env!("CARGO_PKG_VERSION"),
                ic::SCHEMA,
                ic::ICECAPS_ABI_VERSION
            );
            for (name, version) in ic::LIBRARIES {
                println!("  {name} {version}");
            }
        }
        Some("probe" | "replay") => match run(dir, scope, options) {
            Ok(json) => println!("{json}"),
            Err(e) => {
                eprintln!("icecaps: {e}");
                std::process::exit(1);
            }
        },
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}
