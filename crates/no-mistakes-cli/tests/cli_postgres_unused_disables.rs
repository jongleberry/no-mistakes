use crate::check_json_snapshot::{assert_saved_fixture_report, rules_path};
use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/unused-postgres-disable-directives/fixture")
}

#[test]
fn check_json_snapshot_postgres_unused_disables() {
    let root = root();
    let cases = [
        ("report", ".no-mistakes.yml"),
        ("advise", "advise.yml"),
        ("ignore", "ignore.yml"),
        ("clean", "clean.yml"),
        ("low", "low.yml"),
    ]
    .map(|(label, config)| (label, root.clone(), root.join(config)));
    crate::check_json_snapshot::assert_saved_fixture("postgres_unused_disables", &cases);
}

#[test]
fn postgres_unused_disables_cover_each_statement_rule_and_skip_unexecuted_text() {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(root())
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let rows = report["rules"].as_array().unwrap();
    for rule in [
        "postgres-required-predicates",
        "postgres-bounded-statements",
        "postgres-no-transformed-uuid-predicates",
        "postgres-lock-ordering",
        "postgres-lock-written-rows-only",
    ] {
        let unused = rows
            .iter()
            .filter(|row| row["rule"] == "unused-disable-directive" && row["target"] == rule)
            .count();
        assert_eq!(unused, 3, "{rule}: {report}");
    }
    assert_eq!(rows.len(), 15, "{report}");
}

#[test]
fn check_json_snapshot_postgres_used_disables() {
    let root = root().parent().unwrap().join("used");
    crate::check_json_snapshot::assert_saved_fixture(
        "postgres_used_disables",
        &[("used", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn postgres_used_disables_are_consumed_by_each_statement_rule() {
    let root = root().parent().unwrap().join("used");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(root)
        .args(["--format", "json", "--include-suppressed"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["rules"], serde_json::json!([]), "{report}");
    assert_eq!(report["advisories"], serde_json::json!([]), "{report}");
    assert_eq!(
        report["suppressed"].as_array().unwrap().len(),
        5,
        "{report}"
    );
}

#[test]
fn check_json_snapshot_postgres_disables_in_helpers_and_variants() {
    let root = root().parent().unwrap().join("edges");
    let cases = [("max", ".no-mistakes.yml"), ("low", "low.yml")]
        .map(|(label, config)| (label, root.clone(), root.join(config)));
    crate::check_json_snapshot::assert_saved_fixture("postgres_disables_in_helpers", &cases);
}

#[test]
fn postgres_template_suppression() {
    let root = rules_path("postgres-no-offset", "fixture", "template-suppression");
    let hosts = root.with_file_name("template-suppression-hosts");
    let mut cases = [".no-mistakes.yml", "ignore.yml", "ratchet.yml"]
        .map(|f| (f, root.clone(), root.join(f)))
        .to_vec();
    cases.push(("hosts", hosts.clone(), hosts.join(".no-mistakes.yml")));
    let reports = assert_saved_fixture_report("postgres_template_suppression", &cases, &[], &[]);
    let findings = reports["hosts"]["report"]["rules"].as_array().unwrap();
    // Each file pairs a failed attempt with the same query using the printed directive.
    let cases = [
        ("later.ts", 3, "--"),
        ("load.cs", 5, "//"),
        ("load.js", 2, "//"),
        ("load.py", 4, "#"),
        ("load.rs", 2, "//"),
        ("load.swift", 4, "//"),
        ("wrapped.js", 3, "//"),
        ("wrapped.py", 5, "#"),
    ];
    assert_eq!(findings.len(), cases.len());
    for (file, line, marker) in cases {
        let finding = findings.iter().find(|f| f["file"] == file).unwrap();
        assert_eq!(finding["line"], line, "{file}");
        let directive = format!("{marker} no-mistakes-disable-next-line postgres-no-offset");
        let context = if marker == "--" {
            "Inside the SQL string"
        } else {
            "In host code, including above an opening quote"
        };
        let advice = format!("{context}, use {directive}");
        assert!(
            finding["message"].as_str().unwrap().contains(&advice),
            "{file}"
        );
        let source = std::fs::read_to_string(hosts.join(file)).unwrap();
        assert!(
            source.lines().any(|text| text.trim() == directive),
            "{file}"
        );
    }
}

#[test]
fn check_json_snapshot_postgres_unknown_next_line() {
    let root = root().parent().unwrap().join("unknown");
    let cases = [("advise", ".no-mistakes.yml"), ("ignore", "ignore.yml")]
        .map(|(label, config)| (label, root.clone(), root.join(config)));
    let reports = assert_saved_fixture_report("postgres_unknown_next_line", &cases, &[], &[]);
    for (label, _, _) in cases {
        let report = &reports[label]["report"];
        let rows = report["advisories"].as_array().unwrap();
        assert_eq!(rows.len(), 1, "{report}");
        assert_eq!(rows[0]["target"], "postgres-no-ofset");
        assert_eq!(rows[0]["line"], 3);
    }
}
