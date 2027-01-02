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
        ("issue-8583/forms.mts", (1, 7)),
        ("issue-8583/origins.mts", (3, 12)),
        ("issue-8584/demo.mts", (1, 0)),
        ("issue-8584/chains.mts", (0, 3)),
        ("issue-8584/origins.mts", (2, 7)),
        ("issue-8585/demo.mts", (1, 0)),
        ("issue-8589/demo.mts", (1, 0)),
        ("issue-8589/keys.mts", (0, 6)),
        ("issue-8589/origins.mts", (2, 9)),
        ("issue-8590/demo.mts", (1, 0)),
        ("issue-8590/forms.mts", (3, 6)),
    ] {
        assert_eq!(count(file), expected, "{file}");
    }
}

#[test]
fn postgres_finite_queries_9767_9788() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/postgres");
    let fixture = |name: &'static str| {
        let dir = root.join(format!("issue-{name}"));
        (name, dir.clone(), dir.join(".no-mistakes.yml"))
    };
    let reports = check_json_snapshot::assert_saved_fixture_report(
        "postgres_finite_queries",
        &[fixture("9767"), fixture("9788"), fixture("9767-mutated")],
        &[],
        &["--include-sql-verdicts"],
    );
    for (name, expected) in [("9767", 7), ("9788", 6)] {
        let verdicts = reports[name]["report"]["sqlVerdicts"].as_array().unwrap();
        let calls: Vec<_> = verdicts
            .iter()
            .filter(|v| v["file"] == "demo.mts")
            .collect();
        assert_eq!(calls.len(), expected);
        // An unmatched optional filter leaves SELECT (), a concrete syntax error.
        // No call should retain a placeholder or an unresolved fragment.
        let invalid = usize::from(name == "9767");
        assert_eq!(
            calls
                .iter()
                .filter(|v| v["status"] == "proven-clear")
                .count(),
            expected - invalid
        );
        assert_eq!(
            calls
                .iter()
                .filter(|v| v["residualReasons"] == serde_json::json!(["invalid-sql"]))
                .count(),
            invalid
        );
    }
    assert_eq!(
        reports["9767-mutated"]["report"]["sqlVerdicts"][0]["status"],
        "abstain"
    );
    let controls = reports["9767"]["report"]["sqlVerdicts"].as_array().unwrap();
    assert_eq!(
        controls
            .iter()
            .filter(|v| v["file"] == "controls.mts" && v["status"] == "abstain")
            .count(),
        2
    );
    let controls = &reports["9788"]["report"];
    for line in [5, 9] {
        assert!(controls["advisories"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["line"] == line));
    }
    assert_eq!(controls["rules"][0]["target"], "ALTER SYSTEM");
    assert_eq!(controls["rules"].as_array().unwrap().len(), 1);
    assert_eq!(controls["rules"][0]["file"], "controls.mts");
}

#[test]
fn postgres_optional_bound_filters_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/postgres");
    let example = root.join("issue-11591");
    let guards = root.join("issue-11591-guards");
    let reports = check_json_snapshot::assert_saved_fixture_report(
        "postgres_optional_bound_filters",
        &[
            ("example", example.clone(), example.join(".no-mistakes.yml")),
            ("guards", guards.clone(), guards.join(".no-mistakes.yml")),
        ],
        &[],
        &["--include-sql-verdicts"],
    );
    let example = &reports["example"]["report"];
    assert_eq!(example["advisories"], serde_json::json!([]));
    assert_eq!(example["sqlVerdicts"][0]["status"], "proven-clear");
    let guards = reports["guards"]["report"]["sqlVerdicts"]
        .as_array()
        .unwrap();
    assert_eq!(guards.len(), 8);
    assert!(guards.iter().all(|v| v["status"] == "abstain"));
}
