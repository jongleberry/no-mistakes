use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn postgres_identifier_issue_8771_check_json_snapshot() {
    let root = rules_path(
        "postgres-no-unbounded-sql-identifier",
        "fixture",
        "issue-8771",
    );
    let report = assert_saved_fixture_report(
        "postgres_identifier_issue_8771",
        &[("max", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let findings = report["max"]["report"]["rules"].as_array().unwrap();
    let actual: std::collections::BTreeSet<_> = findings
        .iter()
        .map(|finding| {
            (
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect();
    // A membership test proves nothing outside the branch it selects.
    let expected: std::collections::BTreeSet<_> = [
        14, 21, 28, 34, 42, 48, 53, 58, 64, 69, 74, 83, 89, 95, 101, 106, 113, 126, 131, 136, 146,
        151, 157, 166, 174, 183, 190, 198,
    ]
    .into_iter()
    .map(|line| ("reported.ts", line))
    .chain([("shadowed.ts", 7)])
    .collect();
    assert_eq!(actual, expected);
    assert_eq!(findings.len(), actual.len());
    for category in ["warnings", "advisories"] {
        assert_eq!(report["max"]["report"][category], serde_json::json!([]));
    }
}
