use crate::check_json_case::case;
use crate::check_json_snapshot::assert_saved_fixture_report;

/// Each rule has one file with a finding and a twin without one.
#[test]
fn conditional_require_consumers_check_json_snapshot() {
    let report = assert_saved_fixture_report(
        "conditional_require_consumers",
        &[case(
            "rules",
            "test-cases/rules/conditional-require-consumers/fixture",
            ".no-mistakes.yml",
        )],
        &[],
        &[],
    );
    let findings: Vec<_> = report["rules"]["report"]["rules"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| (finding["rule"].as_str(), finding["file"].as_str()))
        .collect();
    assert_eq!(
        findings,
        [
            (Some("forbidden-dependencies"), Some("src/api.js")),
            (Some("test-correspondence"), Some("src/receipt.test.js")),
            (
                Some("test-no-live-repository-scan"),
                Some("tools/workflows.js")
            ),
        ]
    );
}
