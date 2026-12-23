//! SQL text built from constants, builders and types another module exports.
//! Each proven case sits beside twins that must stay unproven.

use super::check_json_snapshot;
use std::path::PathBuf;

#[test]
fn postgres_sql_imported_constants_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/sql-imported-constants");
    let reports = check_json_snapshot::assert_saved_fixture_report(
        "postgres_sql_imported_constants",
        &[
            ("verdicts", root.clone(), root.join(".no-mistakes.yml")),
            ("violations", root.clone(), root.join("violations.yml")),
            // The five issues' own files, with the lock inventory rule.
            ("demos", root.clone(), root.join("demos.yml")),
        ],
        &[],
        &["--include-sql-verdicts"],
    );

    let verdicts = reports["verdicts"]["report"]["sqlVerdicts"]
        .as_array()
        .unwrap();
    // Proven and unproven statements in each file.
    let count = |file: &str| {
        let of_file = verdicts.iter().filter(|v| v["file"] == file);
        let proven = of_file
            .clone()
            .filter(|v| v["status"] == "proven-clear")
            .count();
        (proven, of_file.count() - proven)
    };
    for (file, expected) in [
        // A write through a re-export reaches the module declaring the list.
        ("barrel-writes/unproven.mts", (0, 14)),
        ("barrel-writes/clean-queries.mts", (2, 0)),
        ("issue-8583/demo.mts", (1, 0)),
        ("issue-8583/forms.mts", (0, 8)),
        ("issue-8583/origins.mts", (2, 13)),
        ("issue-8584/demo.mts", (1, 0)),
        ("issue-8584/chains.mts", (0, 3)),
        ("issue-8584/origins.mts", (2, 7)),
        // Not fixed: derived rows with a boolean filter stay unproven.
        ("issue-8585/demo.mts", (0, 1)),
        ("issue-8589/demo.mts", (1, 0)),
        ("issue-8589/keys.mts", (0, 6)),
        ("issue-8589/origins.mts", (2, 9)),
        ("issue-8590/demo.mts", (1, 0)),
        ("issue-8590/forms.mts", (3, 6)),
    ] {
        assert_eq!(count(file), expected, "{file}");
    }
}
