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
        &[
            ("max", root.clone(), root.join(".no-mistakes.yml")),
            ("medium", root.clone(), root.join(".no-mistakes-medium.yml")),
        ],
        &[],
        &[],
    );
    // Every query in reported.ts, and nothing in clean.ts, at both levels.
    let expected: Vec<_> = [
        5, 10, 15, 20, 25, 30, 35, 41, 46, 51, 57, 62, 67, 72, 77, 84, 94,
    ]
    .into_iter()
    .map(|line| ("reported.ts", line))
    .collect();
    for effort in ["max", "medium"] {
        let findings = report[effort]["report"]["rules"].as_array().unwrap();
        let actual: Vec<_> = findings
            .iter()
            .map(|finding| {
                (
                    finding["file"].as_str().unwrap(),
                    finding["line"].as_u64().unwrap(),
                )
            })
            .collect();
        assert_eq!(actual, expected, "{effort}");
        for category in ["warnings", "advisories"] {
            assert_eq!(report[effort]["report"][category], serde_json::json!([]));
        }
    }
}
