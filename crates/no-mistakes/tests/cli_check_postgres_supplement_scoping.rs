use super::check_json_snapshot::{assert_saved_fixture, assert_saved_fixture_report, rules_path};
use std::path::PathBuf;
use std::process::Command;

fn coverage_scoping_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/coverage-scoping")
}

#[test]
fn postgres_routine_drop_scope_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/routine-drop-scope");
    let cases = [
        ("conditional-cascade", "conditional-cascade", "check.yml"),
        ("later-schema", "later-schema", "check.yml"),
        ("owned-empty", "owned-empty", "check.yml"),
        ("adjacent-quoted", "adjacent-quoted", "check.yml"),
        ("quoted-control", "quoted-control", "check.yml"),
        ("argument-modes", "argument-modes", "check.yml"),
        ("rollback-relation", "rollback-relation", "check.yml"),
        ("bounded-join", "bounded-join", "check.yml"),
        ("indexed-schemas", "indexed-schemas", "check.yml"),
        ("caught-schema", "caught-schema", "check.yml"),
        ("escaped-handler", "escaped-handler", "check.yml"),
        ("case-handler", "case-handler", "check.yml"),
        ("labeled-exit", "labeled-exit", "check.yml"),
        ("plain-do", "plain-do", "check.yml"),
        ("sibling-handler", "sibling-handler", "check.yml"),
        ("long-schema", "long-schema", "check.yml"),
        ("invalid-length", "invalid-length", "check.yml"),
        ("exit-skips-rollback", "exit-skips-rollback", "check.yml"),
        ("if-equality-exit", "if-equality-exit", "check.yml"),
        ("if-select-exit", "if-select-exit", "check.yml"),
        ("if-commit", "if-commit", "check.yml"),
        ("if-definite-rollback", "if-definite-rollback", "check.yml"),
        ("workflow-marker", "workflow-marker", "check.yml"),
        ("stale-allowances", "stale-allowances", "check.yml"),
        ("indexed-schemas-owner", "indexed-schemas", "archive.yml"),
        ("argument-modes-owner", "argument-modes", "archive.yml"),
        ("moved-schema", "moved-schema", "check.yml"),
        ("shadowed-move", "shadowed-move", "check.yml"),
        ("destination-only", "destination-only", "check.yml"),
        ("implicit-catalog", "implicit-catalog", "check.yml"),
        ("role-source", "role-source", "check.yml"),
        ("unknown-path", "unknown-path", "check.yml"),
        ("source-only", "source-only", "check.yml"),
        ("savepoint", "savepoint", "check.yml"),
        ("rolled-back-routine", "rolled-back-routine", "check.yml"),
        ("committed-routine", "rolled-back-routine", "archive.yml"),
        ("rollback-policy", "rolled-back-routine", "policy.yml"),
        ("empty-statements", "empty-statements", "check.yml"),
        ("rolled-back-execute", "rolled-back-execute", "check.yml"),
        ("committed-execute", "committed-execute", "check.yml"),
        ("existing-schema", "existing-schema", "check.yml"),
        ("relation-only", "existing-schema", "relation-only.yml"),
        ("recreated-schema", "recreated-schema", "check.yml"),
        ("unrelated-schema", "unrelated-schema", "check.yml"),
    ]
    .map(|(name, case, config)| {
        let fixture = root.join(case);
        (name, fixture.clone(), fixture.join(config))
    });
    assert_saved_fixture("postgres_routine_drop_scope", &cases);
}

#[test]
fn postgres_routine_drop_escapes_control_characters_in_stderr() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/codebase-analysis/postgres-catalog-supplement/routine-drop-scope/quoted-control",
    );
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(root)
        .args(["--config", "check.yml", "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains(r"retired\nname"), "{stderr:?}");
    assert!(!stderr.contains("retired\nname"), "{stderr:?}");
}

#[test]
fn postgres_routine_drop_escapes_workflow_markers_in_stderr() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/codebase-analysis/postgres-catalog-supplement/routine-drop-scope/workflow-marker",
    );
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(root)
        .args(["--config", "check.yml", "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains(r"legacy\u{23}#[review-fixture]"),
        "{stderr:?}"
    );
    assert!(!stderr.contains("##[review-fixture]"), "{stderr:?}");
}

#[test]
fn postgres_supplement_preserves_multischema_tables_when_catalog_schema_is_narrower() {
    let root = coverage_scoping_root();
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .args(["--config", "coverage-scoping.yml", "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let rules = report["rules"].as_array().unwrap();
    assert!(
        rules.iter().any(|finding| {
            finding["rule"] == "postgres-table-shape"
                && finding["target"]
                    .as_str()
                    .is_some_and(|t| t.contains("items"))
        }),
        "{report}"
    );
}

#[test]
fn postgres_supplement_lagging_catalog_database_treatment_keeps_catalogued_findings() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .args([
            "--config",
            "lagging-catalog-opaque.yml",
            "--catalog-conflict-treatment",
            "database",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let rules = report["rules"].as_array().unwrap();
    assert!(
        rules.iter().any(|finding| {
            finding["rule"] == "postgres-table-shape" && finding["target"] == "table:accounts"
        }),
        "{report}"
    );
}

#[test]
fn postgres_supplement_cross_schema_partition_leaf_issue_6213() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/issue-6213/fixture");
    assert_saved_fixture(
        "postgres_catalog_supplement_issue_6213",
        &[("issue-6213", root, PathBuf::new())],
    );
}

#[test]
fn postgres_runtime_table_shapes_check_json_snapshot() {
    let root = rules_path("postgres-explicit-columns", "fixture", "runtime-tables");
    let reports = assert_saved_fixture_report(
        "postgres_runtime_table_shapes",
        &[
            ("declared", root.clone(), root.join(".no-mistakes.yml")),
            ("control", root.clone(), root.join("control.yml")),
            ("ignore", root.clone(), root.join("ignore.yml")),
            ("invalid_pattern", root.clone(), root.join("invalid.yml")),
            ("placeholder", root.clone(), root.join("placeholders.yml")),
        ],
        &[],
        &[],
    );
    let declared = &reports["declared"]["report"];
    let findings = declared["rules"].as_array().unwrap();
    assert!(findings.iter().any(|finding| {
        finding["target"] == "public.events_202601"
            && finding["message"]
                .as_str()
                .unwrap()
                .contains("all 3 columns")
    }));
    let advisories = declared["advisories"].as_array().unwrap();
    assert!(advisories.iter().any(|finding| finding["line"] == 8));
    assert!(advisories
        .iter()
        .all(|finding| finding["line"] != 4 && finding["line"] != 20));
    assert_eq!(reports["control"]["report"]["rules"], serde_json::json!([]));
    assert_eq!(
        reports["ignore"]["report"]["advisories"],
        serde_json::json!([])
    );
    assert_eq!(reports["invalid_pattern"]["exitCode"], 2);

    let placeholder = &reports["placeholder"]["report"];
    let findings = placeholder["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["target"], "public.events_202601");
    let advisories = placeholder["advisories"].as_array().unwrap();
    for line in [13, 17, 21] {
        assert!(
            advisories.iter().any(|finding| {
                finding["line"] == line
                    && finding["target"] == "select-star"
                    && finding["message"]
                        .as_str()
                        .unwrap()
                        .contains("unresolved interpolated relation")
            }),
            "missing interpolation advisory on line {line}"
        );
    }
}
