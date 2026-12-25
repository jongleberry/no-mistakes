use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn postgres_identifier_issue_9248_check_json_snapshot() {
    let root = rules_path(
        "postgres-no-unbounded-sql-identifier",
        "fixture",
        "issue-9248",
    );
    let report = assert_saved_fixture_report(
        "postgres_identifier_issue_9248",
        &[("max", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let findings = report["max"]["report"]["rules"].as_array().unwrap();
    let mut actual: Vec<_> = findings
        .iter()
        .map(|finding| {
            (
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect();
    actual.sort_unstable();
    let expected: Vec<_> = [
        10, 13, 16, 19, 22, 25, 29, 33, 36, 39, 42, 45, 48, 51, 54, 58, 63, 67, 70, 73, 77, 81,
    ]
    .into_iter()
    .map(|line| ("reported.ts", line))
    .collect();
    assert_eq!(actual, expected);
    for category in ["warnings", "advisories"] {
        assert_eq!(report["max"]["report"][category], serde_json::json!([]));
    }
}
