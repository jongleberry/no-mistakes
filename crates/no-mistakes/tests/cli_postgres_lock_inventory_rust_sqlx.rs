use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
use serde_json::Value;
use std::process::Command;

fn inventory(root: &std::path::Path) -> (Option<i32>, Value) {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["postgres", "lock-inventory", "--root"])
        .arg(root)
        .args(["--config", ".no-mistakes.yml"])
        .output()
        .unwrap();
    (
        output.status.code(),
        serde_json::from_slice(&output.stdout).unwrap(),
    )
}

#[test]
fn rust_sqlx_inventory_and_check_report_the_same_unadmitted_file() {
    let root = rules_path("postgres-lock-inventory", "fixture", "rust-sqlx");
    let unselected = rules_path("postgres-lock-inventory", "fixture", "rust-sqlx-unselected");
    let cases = [
        ("selected", root.clone(), root.join(".no-mistakes.yml")),
        (
            "unselected",
            unselected.clone(),
            unselected.join(".no-mistakes.yml"),
        ),
    ];
    let reports =
        assert_saved_fixture_report("postgres_lock_inventory_rust_sqlx", &cases, &[], &[]);
    let (code, cli) = inventory(&root);
    assert_eq!(code, Some(1));
    let library = no_mistakes::postgres_lock_inventory::run(
        &no_mistakes::postgres_lock_inventory::PostgresLockInventoryOptions {
            root: root.clone(),
            config: Some(".no-mistakes.yml".into()),
            write_baseline: false,
        },
    )
    .unwrap();
    assert_eq!(cli, serde_json::to_value(library).unwrap());
    let findings = reports["selected"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["file"], cli["failedScans"][0]["file"]);
    assert_eq!(findings[0]["line"], cli["failedScans"][0]["line"]);
    assert!(findings[0]["message"]
        .as_str()
        .unwrap()
        .contains(cli["failedScans"][0]["reason"].as_str().unwrap()));
    let (code, quiet) = inventory(&unselected);
    assert_eq!(code, Some(0));
    assert_eq!(quiet["unanalyzed"], serde_json::json!([]));
    assert_eq!(
        reports["unselected"]["report"]["rules"],
        serde_json::json!([])
    );
}
