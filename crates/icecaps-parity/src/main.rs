// SPDX-License-Identifier: LGPL-2.1-or-later
//! `icecaps-parity [PARITY_DIR] [--facts OUT_DIR]`: runs the shared EDID vectors through AudioCaps
//! and DisplayCaps and prints every difference from the expected answers. Exit 0 when the gate
//! passes (every difference is a filed bug in `known-differences.tsv`), 1 otherwise. `--facts`
//! also writes each library's facts per vector, for filing bugs.

use std::path::PathBuf;

fn main() {
    let mut args = std::env::args().skip(1);
    let mut dir = icecaps_parity::default_dir();
    let mut facts_out: Option<PathBuf> = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--facts" => facts_out = args.next().map(PathBuf::from),
            "-h" | "--help" => {
                println!("usage: icecaps-parity [PARITY_DIR] [--facts OUT_DIR]");
                return;
            }
            d => dir = PathBuf::from(d),
        }
    }
    let report = match icecaps_parity::run(&dir) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("icecaps-parity: {e}");
            std::process::exit(2);
        }
    };
    if let Some(out) = facts_out {
        std::fs::create_dir_all(&out).expect("facts dir");
        for v in &report.vectors {
            let raw = std::fs::read(dir.join("edid").join(format!("{v}.bin"))).expect("vector");
            for lib in icecaps_parity::LIBRARIES {
                let f = icecaps_parity::library_facts(lib, v, &raw).expect("facts");
                let text = serde_json::to_string_pretty(&f).expect("json") + "\n";
                std::fs::write(out.join(format!("{v}.{lib}.json")), text).expect("write");
            }
        }
    }
    println!(
        "parity: {} vectors x {} libraries",
        report.vectors.len(),
        icecaps_parity::LIBRARIES.len()
    );
    for d in &report.differences {
        println!(
            "  {} {:<11} {:<24} {}: expected {}, got {}",
            if d.bug.is_some() { "known" } else { "DIFF " },
            d.library,
            d.vector,
            d.field,
            d.expected,
            d.got,
        );
        if let Some(b) = &d.bug {
            println!("        filed: {b}");
        }
    }
    for s in &report.stale {
        println!("  STALE {s} (no longer differs: remove it from known-differences.tsv)");
    }
    let unexplained = report.unexplained().count();
    println!(
        "parity: {} differences, {} filed, {} unexplained, {} stale -> {}",
        report.differences.len(),
        report.differences.len() - unexplained,
        unexplained,
        report.stale.len(),
        if report.passes() { "PASS" } else { "FAIL" }
    );
    std::process::exit(i32::from(!report.passes()));
}
