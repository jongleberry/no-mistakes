use std::path::PathBuf;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/expr-check")
}

#[test]
fn postgres_supplement_expr_token_boundaries_and_single_literal_in() {
    let root = fixture();
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_expr_check",
        &[("expr_check", root.clone(), root.join("expr-check.yml"))],
        &[],
        &[],
    );
    let expr_check = &reports["expr_check"];
    assert_eq!(expr_check["exitCode"], 0, "{expr_check}");
    let warnings = expr_check["report"]["warnings"].as_array().unwrap();
    assert!(
        warnings.iter().any(|warning| {
            warning
                .as_str()
                .is_some_and(|text| text.contains("constraint:public.items.items_x_check"))
        }),
        "{expr_check}"
    );
    assert!(
        !warnings.iter().any(|warning| {
            warning
                .as_str()
                .is_some_and(|text| text.contains("items_status_single_in"))
        }),
        "{expr_check}"
    );
}
