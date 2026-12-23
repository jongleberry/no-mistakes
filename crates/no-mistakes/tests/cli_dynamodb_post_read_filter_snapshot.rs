use std::path::PathBuf;

#[test]
fn dynamodb_filter_variables_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/filter-variables");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "dynamodb_access_safety_filter_variables",
        &[
            ("advise", root.clone(), root.join(".no-mistakes.yml")),
            ("report", root.clone(), root.join("report.yml")),
        ],
        &[],
        &[],
    );
    assert_eq!(reports["report"]["exitCode"], 1);
}
