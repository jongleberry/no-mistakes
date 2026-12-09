use std::path::PathBuf;
use std::process::Command;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture")
}

#[test]
fn postgres_supplement_offline_bounded_proves_immediate_primary_key_only() {
    let root = fixture();
    let ok = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("offline-bounded-pk.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(ok.status.code(), Some(0));
    let ok_report: serde_json::Value = serde_json::from_slice(&ok.stdout).unwrap();
    assert_eq!(ok_report["rules"], serde_json::json!([]));

    let unbounded = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("offline-bounded-unbounded.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(unbounded.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&unbounded.stdout).unwrap();
    let targets: Vec<_> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["rule"] == "postgres-bounded-statements")
        .map(|row| row["target"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        targets,
        vec![
            "table:public.accounts".to_string(),
            "table:public.deferred_accounts".to_string()
        ]
    );
}

#[test]
fn postgres_migration_query_rules_run_without_a_catalog() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-migration-query-rules/fixture");
    let report = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_migration_query_rules",
        &[("migration-only", root, PathBuf::new())],
        &[],
        &[],
    );
    let result = &report["migration-only"];
    assert_eq!(result["exitCode"], 1, "{result}");
    let checked = &result["report"];
    let rules = checked["rules"].as_array().unwrap();
    for rule in [
        "postgres-bounded-statements",
        "postgres-explicit-columns",
        "postgres-lock-ordering",
        "postgres-no-duplicate-keyed-lookups",
        "postgres-no-transformed-uuid-predicates",
        "postgres-redundant-index",
        "postgres-required-predicates",
    ] {
        assert!(
            rules.iter().any(|finding| finding["rule"] == rule),
            "{rule}: {checked}"
        );
    }
}
