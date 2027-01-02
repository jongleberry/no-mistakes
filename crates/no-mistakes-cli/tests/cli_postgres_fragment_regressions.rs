// no-mistakes-disable-file test-correspondence: These integration tests exercise check and sql-relations through the compiled CLI.
use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
use serde_json::{json, Value};
use std::process::Command;

fn report(name: &str) -> Value {
    let root = rules_path("postgres-sql-verdicts", "fixture", name);
    let config = root.join(".no-mistakes.yml");
    assert_saved_fixture_report(
        &name.replace('-', "_"),
        &[(name, root, config)],
        &[],
        &["--timeout", "0", "--lock-timeout", "0"],
    )[name]["report"]
        .take()
}

#[test]
fn conditional_offset_after_import_check_json_snapshot() {
    let result = report("fragment-conditional");
    let rows = result["rules"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().any(|row| row["line"] == 8));
    assert!(rows.iter().any(|row| row["line"] == 17));
}

#[test]
fn suppressed_offset_before_conditional_tail_check_json_snapshot() {
    let result = report("fragment-suppressed");
    let rows = result["rules"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["line"], 19);
    assert_eq!(result["advisories"], json!([]));
}

#[test]
fn imported_fragment_lock_reason_check_json_snapshot() {
    let result = report("fragment-reason");
    let rows = result["rules"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["line"], 9);
    assert_eq!(rows[0]["target"], "for-share");
    assert_eq!(result["advisories"], json!([]));
}

#[test]
fn exported_fragment_reason_outside_rule_paths_check_json_snapshot() {
    let root = rules_path("postgres-lock-reason", "fixture", "exported-fragment-scope");
    let cases = [(
        "exported-fragment-scope",
        root.clone(),
        root.join(".no-mistakes.yml"),
    )];
    let reports = assert_saved_fixture_report(
        "postgres_lock_reason_exported_fragment_scope",
        &cases,
        &[],
        &["--timeout", "0", "--lock-timeout", "0"],
    );
    let rows = reports["exported-fragment-scope"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(
        rows.iter()
            .all(|row| row["file"] == "src/run.mts" && row["target"] == "for-share"),
        "{rows:?}"
    );
    let mut lines: Vec<u64> = rows
        .iter()
        .map(|row| row["line"].as_u64().unwrap())
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, [6], "{rows:?}");
}

#[test]
fn executor_relations_keep_known_tables_before_an_unresolved_append() {
    let root = rules_path("postgres-sql-verdicts", "fixture", "fragment-relation");
    let runtime = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("XDG_RUNTIME_DIR", runtime.path())
        .current_dir(root)
        .args([
            "sql-relations",
            "--root",
            ".",
            "--import-specifier",
            "@example/db",
            "--executor-name",
            "query",
            "--format",
            "json",
            "run.mts",
            "parts.mts",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        result["relations"],
        json!([
            {"file":"run.mts","line":8,"relation":"books","access":"read"},
            {"file":"run.mts","line":16,"relation":"authors","access":"read"}
        ])
    );
    assert_eq!(
        result["unresolved"],
        json!([
            {"file":"run.mts","line":8,"reason":"unread-argument"},
            {"file":"run.mts","line":16,"reason":"unread-argument"}
        ])
    );
}

#[test]
fn repeated_applications_share_one_input_explanation() {
    let root = rules_path("postgres-sql-verdicts", "fixture", "fragment-inputs");
    let runtime = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("XDG_RUNTIME_DIR", runtime.path())
        .current_dir(root)
        .args([
            "check",
            "--root",
            ".",
            "--config",
            ".no-mistakes-applications.yml",
            "--format",
            "human",
        ])
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        output.status.success(),
        "{stdout} {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        stdout.matches("cannot determine SQL from `clause`").count(),
        1,
        "{stdout}"
    );
    assert_eq!(stdout.matches("known SQL prefix").count(), 1, "{stdout}");
    for label in ["primary\" (#1)", "audit\" (#2)"] {
        assert!(
            stdout.contains(&format!("{label}: postgres-no-duplicate-keyed-lookups")),
            "{stdout}"
        );
    }
}
