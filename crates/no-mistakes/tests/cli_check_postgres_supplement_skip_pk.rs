use std::path::PathBuf;
use std::process::Command;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture")
}

#[test]
fn postgres_supplement_skip_keeps_primary_key_when_only_include_column_drifts() {
    let root = fixture();
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("skip-include-pk.yml"))
        .args(["--format", "json"])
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
    assert!(
        report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| {
                warning
                    .as_str()
                    .is_some_and(|text| text.contains("column:public.accounts.payload"))
            }),
        "{report}"
    );
}

#[test]
fn postgres_supplement_skip_keeps_primary_index_name_for_key_column_types() {
    let root = fixture();
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("skip-include-pk-key-types.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let rules = report["rules"].as_array().unwrap();
    assert!(
        rules.iter().any(|finding| {
            finding["rule"] == "postgres-key-column-types"
                && finding["target"] == "constraint:accounts.accounts_pkey"
        }),
        "{report}"
    );
}

fn run_reserved_suffix_case(config_name: &str) -> Vec<String> {
    let root = fixture();
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join(config_name))
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(
        report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| {
                warning
                    .as_str()
                    .is_some_and(|text| text.contains("column:public.users.id"))
            }),
        "{report}"
    );
    let mut targets: Vec<String> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            assert_eq!(finding["rule"], "postgres-column-naming", "{report}");
            finding["target"].as_str().unwrap().to_owned()
        })
        .collect();
    targets.sort();
    targets
}

#[test]
fn postgres_supplement_skip_withholds_reserved_suffix_when_referenced_column_drifts() {
    assert_eq!(
        run_reserved_suffix_case("skip-reserved-suffix-fk.yml"),
        vec!["column:orders.orphan_user_id".to_owned()]
    );
    assert_eq!(
        run_reserved_suffix_case("skip-reserved-suffix-wrong-target.yml"),
        vec![
            "column:composite_links.user_id".to_owned(),
            "column:order_items.user_id".to_owned(),
            "column:orders.orphan_user_id".to_owned(),
            "column:orders.user_id".to_owned(),
        ]
    );
    assert_eq!(
        run_reserved_suffix_case("skip-reserved-suffix-no-follow.yml"),
        vec![
            "column:composite_links.user_id".to_owned(),
            "column:order_items.user_id".to_owned(),
            "column:orders.orphan_user_id".to_owned(),
        ]
    );
}
