use std::path::PathBuf;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/review-5688")
}

#[test]
fn postgres_review_5688_qualified_builtin_and_default_opclass_snapshot() {
    let root = fixture();
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_review_5688",
        &[("review_5688", root.clone(), root.join("review-5688.yml"))],
        &[],
        &[],
    );
    let report = &reports["review_5688"];
    assert_eq!(report["exitCode"], 1, "{report}");
    assert_eq!(
        report["report"]["warnings"].as_array().unwrap().len(),
        0,
        "{report}"
    );
    let rules = report["report"]["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 1, "{report}");
    assert_eq!(rules[0]["rule"], "postgres-column-check-constraints");
    assert_eq!(rules[0]["target"], "column:accounts.retry_count");
}
