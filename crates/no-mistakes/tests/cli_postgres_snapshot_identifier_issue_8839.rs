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
    // Every query that uses an open value in these files, and nothing in their
    // clean twins, clean.ts and annotation-places.ts.
    let object_copies = [
        16, 22, 28, 34, 40, 46, 52, 57, 62, 67, 73, 79, 86, 93, 101, 111,
    ]
    .map(|line| ("object-copies-open.ts", line));
    let other_writes = [9, 15, 21, 27, 33, 39, 45, 51, 57, 63, 69, 75, 84]
        .map(|line| ("other-writes-open.ts", line));
    let open_objects = [6, 12, 18, 23, 28, 33, 39, 44].map(|line| ("open-objects.ts", line));
    let open_patterns = [6, 11].map(|line| ("pattern-types-open.ts", line));
    let reported = [
        5, 10, 15, 20, 25, 30, 35, 41, 46, 51, 57, 62, 67, 72, 77, 84, 94, 103, 108, 114, 119, 126,
        133, 140, 166, 171, 176, 181, 187, 193, 197, 204, 210, 220, 225, 230, 239, 246, 252, 257,
        262, 267,
    ]
    .map(|line| ("reported.ts", line));
    let appending = [9, 89].map(|line| ("appending-functions-open.ts", line));
    let key_types = [13, 17, 22, 26].map(|line| ("key-types-open.ts", line));
    let self_types = [11, 16, 21].map(|line| ("self-types-open.ts", line));
    let expected: Vec<_> = appending
        .into_iter()
        .chain(key_types)
        .chain(object_copies)
        .chain(open_objects)
        .chain(other_writes)
        .chain(open_patterns)
        .chain(reported)
        .chain(self_types)
        .collect();
    assert_eq!(actual, expected);
    for category in ["warnings", "advisories"] {
        assert_eq!(report["max"]["report"][category], serde_json::json!([]));
    }
}
