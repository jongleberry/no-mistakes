use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn postgres_rust_sqlx_unbounded_identifiers_check_json_snapshot() {
    let root = rules_path(
        "postgres-no-unbounded-sql-identifier",
        "fixture",
        "rust-sqlx",
    );
    let counter = root.parent().unwrap().join("rust-sqlx-counter");
    let report = assert_saved_fixture_report(
        "postgres_rust_sqlx_unbounded_identifiers",
        &[
            ("identifiers", root.clone(), root.join(".no-mistakes.yml")),
            ("counter", counter.clone(), counter.join(".no-mistakes.yml")),
        ],
        &[],
        &[],
    );
    let counter_report = &report["counter"];
    assert_eq!(counter_report["exitCode"], 0);
    assert!(counter_report["report"]["rules"]
        .as_array()
        .unwrap()
        .is_empty());
    let report = &report["identifiers"]["report"];
    assert!(report["incomplete"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| {
            entry["consumer"] == "postgres-no-unbounded-sql-identifier"
                && entry["file"] == "src/invalid.rs"
        }));
}
