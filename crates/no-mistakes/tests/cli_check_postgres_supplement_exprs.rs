use std::path::PathBuf;
use std::process::Command;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/expr-check")
}

#[test]
fn postgres_supplement_expr_token_boundaries_and_single_literal_in() {
    let root = fixture();
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("expr-check.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let warnings = report["warnings"].as_array().unwrap();
    assert!(
        warnings.iter().any(|warning| {
            warning
                .as_str()
                .is_some_and(|text| text.contains("constraint:public.items.items_x_check"))
        }),
        "{report}"
    );
    assert!(
        !warnings.iter().any(|warning| {
            warning
                .as_str()
                .is_some_and(|text| text.contains("items_status_single_in"))
        }),
        "{report}"
    );
}
