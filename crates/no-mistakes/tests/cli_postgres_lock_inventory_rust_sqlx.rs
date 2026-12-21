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

fn categories(report: &Value) -> Vec<(&str, u64)> {
    report["sites"]
        .as_array()
        .unwrap()
        .iter()
        .map(|site| {
            (
                site["category"].as_str().unwrap(),
                site["line"].as_u64().unwrap(),
            )
        })
        .collect()
}

#[test]
fn rust_sqlx_inventory_and_check_agree_on_admitted_lock_sites() {
    let name = |case: &str| rules_path("postgres-lock-inventory", "fixture", case);
    let cases = [
        "rust-sqlx",
        "rust-sqlx-dynamic",
        "rust-sqlx-clean",
        "rust-sqlx-invalid",
    ]
    .map(|case| (case, name(case), name(case).join(".no-mistakes.yml")));
    let unselected = name("rust-sqlx-unselected");
    let mut all = cases.to_vec();
    all.push((
        "rust-sqlx-unselected",
        unselected.clone(),
        unselected.join(".no-mistakes.yml"),
    ));
    let reports = assert_saved_fixture_report("postgres_lock_inventory_rust_sqlx", &all, &[], &[]);

    let (_, selected) = inventory(&name("rust-sqlx"));
    assert_eq!(
        categories(&selected),
        [("for-update", 3), ("helper", 6), ("for-update", 7)]
    );
    assert_eq!(selected["unanalyzed"], serde_json::json!([]));
    let library = no_mistakes::postgres_lock_inventory::run(
        &no_mistakes::postgres_lock_inventory::PostgresLockInventoryOptions {
            root: name("rust-sqlx"),
            config: Some(".no-mistakes.yml".into()),
            write_baseline: false,
        },
    )
    .unwrap();
    assert_eq!(selected, serde_json::to_value(library).unwrap());

    // Every file the standalone inventory cannot analyze is also a `check` finding.
    for (case, reason) in [
        ("rust-sqlx-dynamic", "executor SQL could not be resolved"),
        ("rust-sqlx-invalid", "Rust source could not be analyzed"),
    ] {
        let (code, report) = inventory(&name(case));
        assert_eq!(code, Some(1), "{case}");
        assert_eq!(report["unanalyzed"][0]["reason"], reason, "{case}");
        let findings = reports[case]["report"]["rules"].as_array().unwrap();
        assert_eq!(findings.len(), 1, "{case}");
        assert_eq!(findings[0]["file"], report["unanalyzed"][0]["file"]);
        assert_eq!(findings[0]["line"], report["unanalyzed"][0]["line"]);
        assert!(findings[0]["message"].as_str().unwrap().contains(reason));
    }

    // Counter-fixtures: no lock sites, and a file configuration does not select.
    for case in ["rust-sqlx-clean", "rust-sqlx-unselected"] {
        let (code, report) = inventory(&name(case));
        assert_eq!(code, Some(0), "{case}");
        assert_eq!(report["sites"], serde_json::json!([]), "{case}");
        assert_eq!(report["unanalyzed"], serde_json::json!([]), "{case}");
        assert_eq!(reports[case]["report"]["rules"], serde_json::json!([]));
    }
}
