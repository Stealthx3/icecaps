// SPDX-License-Identifier: LGPL-2.1-or-later
//! P0 gate: AudioCaps and DisplayCaps give the expected answer for every shared EDID vector, or
//! the difference is a filed bug listed in `parity/known-differences.tsv`.

#[test]
fn every_vector_matches_or_is_a_filed_bug() {
    let report = icecaps_parity::run(&icecaps_parity::default_dir()).expect("vectors load");
    assert!(report.vectors.len() >= 21, "the set has every vector");
    let unexplained: Vec<String> = report
        .unexplained()
        .map(|d| {
            format!(
                "{} {} {}: expected {}, got {}",
                d.library, d.vector, d.field, d.expected, d.got
            )
        })
        .collect();
    assert!(
        unexplained.is_empty(),
        "unexplained differences:\n{}",
        unexplained.join("\n")
    );
    assert!(
        report.stale.is_empty(),
        "fixed, remove from known-differences.tsv: {:?}",
        report.stale
    );
}

#[test]
fn both_libraries_refuse_an_empty_edid() {
    for lib in icecaps_parity::LIBRARIES {
        let f = icecaps_parity::library_facts(lib, "empty", &[]).unwrap();
        assert_eq!(f["result"], "empty", "{lib}");
    }
}
