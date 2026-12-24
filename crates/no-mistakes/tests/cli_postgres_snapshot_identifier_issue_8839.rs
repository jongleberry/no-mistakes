use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn postgres_identifier_issue_8839_check_json_snapshot() {
    let root = rules_path(
        "postgres-no-unbounded-sql-identifier",
        "fixture",
        "issue-8839",
    );
    let report = assert_saved_fixture_report(
        "postgres_identifier_issue_8839",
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
    // Every query in reported.ts, and nothing in clean.ts.
    let expected: Vec<_> = [
        5, 10, 15, 20, 25, 30, 35, 41, 46, 51, 57, 62, 67, 72, 77, 84, 94, 103, 108, 114, 119, 126,
        133, 140, 166, 171, 176, 181, 187, 193, 197, 204, 210, 220, 225, 230, 239, 246, 252, 257,
        262, 267,
    ]
    .into_iter()
    .map(|line| ("reported.ts", line))
    .collect();
    assert_eq!(actual, expected);
    for category in ["warnings", "advisories"] {
        assert_eq!(report["max"]["report"][category], serde_json::json!([]));
    }
}
