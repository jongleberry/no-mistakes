use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn postgres_identifier_issue_9166_check_json_snapshot() {
    let root = rules_path(
        "postgres-no-unbounded-sql-identifier",
        "fixture",
        "issue-9166",
    );
    let report = assert_saved_fixture_report(
        "postgres_identifier_issue_9166",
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
    // Every query that uses an open value in the open file, and nothing in its
    // closed twin chain-spread-closed.ts nor in the controls that close the copy.
    let expected: Vec<_> = [16, 21, 27, 32, 38, 43, 48, 53, 64, 68, 78]
        .map(|line| ("chain-spread-open.ts", line))
        .into_iter()
        .collect();
    assert_eq!(actual, expected);
    for category in ["warnings", "advisories"] {
        assert_eq!(report["max"]["report"][category], serde_json::json!([]));
    }
}
