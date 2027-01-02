use super::check_json_clean::assert_saved_fixture_clean;
use super::check_json_snapshot::{assert_saved_fixture, rules_path};
use std::process::Command;

#[test]
fn postgres_identifier_imported_builders_check_json_snapshot() {
    let root = rules_path(
        "postgres-no-unbounded-sql-identifier",
        "fixture",
        "issue-3073-imported-builders",
    );
    assert_saved_fixture_clean(
        "postgres_identifier_imported_builders_clean",
        &[("max", root.clone(), root.join(".no-mistakes.yml"))],
    );
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join(".no-mistakes-negative.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(
        report["rules"].as_array().unwrap().iter().any(|finding| {
            finding["file"] == "src/dirty.ts" && finding["line"] == 9 && finding["target"] == "raw"
        }),
        "typed executor callback must retain raw append finding: {report}"
    );
    assert_saved_fixture(
        "postgres_identifier_imported_builders_negative",
        &[("max", root.clone(), root.join(".no-mistakes-negative.yml"))],
    );
}

#[test]
fn postgres_identifier_builder_runtime_consumers_check_json_snapshot() {
    let fixtures = rules_path(
        "postgres-no-unbounded-sql-identifier",
        "fixture",
        "builder-runtime-consumers",
    );
    let cases: Vec<_> = ["dynamic", "conditional", "conditional-require", "clean"]
        .into_iter()
        .map(|scenario| {
            let root = fixtures.join(scenario);
            let config = root.join(".no-mistakes.yml");
            (scenario, root, config)
        })
        .collect();
    assert_saved_fixture("postgres_identifier_builder_runtime_consumers", &cases);
}

#[test]
fn postgres_identifier_imported_conditional_append_check_json_snapshot() {
    let root = rules_path(
        "postgres-no-unbounded-sql-identifier",
        "fixture",
        "issue-3599-imported-append",
    );
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .args(["--format", "json", "--jobs", "1", "--lock-timeout", "0"])
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let lines: Vec<_> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    assert_eq!(
        lines,
        [27, 31],
        "only open identifier controls report: {report}"
    );
    assert_saved_fixture(
        "postgres_identifier_imported_conditional_append",
        &[("max", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn postgres_identifier_imported_append_controls_check_json_snapshot() {
    let root = rules_path(
        "postgres-no-unbounded-sql-identifier",
        "fixture",
        "issue-3599-imported-append",
    );
    assert_saved_fixture_clean(
        "postgres_identifier_imported_append_controls",
        &[("max", root.clone(), root.join(".no-mistakes-controls.yml"))],
    );
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join(".no-mistakes-guards.yml"))
        .args(["--format", "json", "--jobs", "1", "--lock-timeout", "0"])
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let lines: Vec<_> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    assert_eq!(
        lines,
        [11, 21, 31, 40, 46, 54, 62],
        "unsafe consumers stay unbounded: {report}"
    );
    assert_saved_fixture(
        "postgres_identifier_imported_append_guards",
        &[("max", root.clone(), root.join(".no-mistakes-guards.yml"))],
    );
}

#[test]
fn postgres_statement_inputs_check_json_snapshot() {
    let root = rules_path("postgres-no-offset", "variants", "statement-inputs");
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_statement_inputs",
        &[("inputs", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &reports["inputs"]["report"];
    let advisories = report["advisories"].as_array().unwrap();
    assert_eq!(advisories.len(), 10);
    assert!(advisories
        .iter()
        .all(|row| row["file"] == "src/controls.mts"));
    assert_eq!(report["rules"].as_array().unwrap().len(), 4);
}

#[test]
fn postgres_bound_return_check_json_snapshot() {
    let root = rules_path("postgres-no-offset", "fixture", "bound-return");
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_bound_return",
        &[("max", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &reports["max"]["report"];
    let rules = report["rules"].as_array().unwrap();
    for file in ["controls.mts", "factory.mts", "run.mts"] {
        assert!(rules.iter().any(|row| row["file"] == file), "{report}");
    }
    let unread = report["advisories"].as_array().unwrap();
    assert_eq!(unread.len(), 10, "{report}");
    assert!(unread.iter().all(|row| row["file"] == "controls.mts"));
}

#[test]
fn postgres_bound_return_branches_check_json_snapshot() {
    let root = rules_path("postgres-no-offset", "fixture", "bound-return-branches");
    assert_saved_fixture(
        "postgres_bound_return_branches",
        &[("max", root.clone(), root.join(".no-mistakes.yml"))],
    );
}
