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
    // Every query that uses an open value in chain-spread-open.ts or
    // shadowed-object-freeze.ts, and nothing in chain-spread-closed.ts,
    // checked-binds-and-types.ts, or the controls.
    let mut expected: Vec<_> = [
        18, 23, 29, 34, 40, 45, 50, 55, 66, 70, 80, 89, 96, 106, 110, 114, 120, 124, 128, 132, 151,
        155, 161, 167, 173,
    ]
    .map(|line| ("chain-spread-open.ts", line))
    .into_iter()
    .collect();
    expected.push(("shadowed-object-freeze.ts", 8));
    expected.sort_unstable();
    assert_eq!(actual, expected);
    for category in ["warnings", "advisories"] {
        assert_eq!(report["max"]["report"][category], serde_json::json!([]));
    }
}
