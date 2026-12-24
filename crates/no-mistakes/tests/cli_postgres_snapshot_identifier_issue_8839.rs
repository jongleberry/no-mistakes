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
    // Every query that uses an open value in these three files, and nothing in
    // clean.ts, annotation-places.ts, pattern-types.ts and open-objects-clean.ts.
    let open_objects = [6, 12, 18, 23, 28, 33, 39, 44].map(|line| ("open-objects.ts", line));
    let open_patterns = [6, 11].map(|line| ("pattern-types-open.ts", line));
    let reported = [
        5, 10, 15, 20, 25, 30, 35, 41, 46, 51, 57, 62, 67, 72, 77, 84, 94, 103, 108, 114, 119, 126,
        133, 140, 166, 171, 176, 181, 187, 193, 197, 204, 210, 220, 225, 230, 239, 246, 252, 257,
        262, 267,
    ]
    .map(|line| ("reported.ts", line));
    let expected: Vec<_> = open_objects
        .into_iter()
        .chain(open_patterns)
        .chain(reported)
        .collect();
    assert_eq!(actual, expected);
    for category in ["warnings", "advisories"] {
        assert_eq!(report["max"]["report"][category], serde_json::json!([]));
    }
}
