use super::{assert_saved_fixture_report, c};

#[test]
fn integration_test_no_mocks_json_matches_snapshot() {
    let fixture = "integration-test-no-mocks/fixture";
    let disabled = format!("{fixture}/suppression");
    let unknown = "integration-test-no-mocks/unit-fixture/playwright-unreadable-dir";
    let reports = assert_saved_fixture_report(
        "integration_test_no_mocks",
        &[
            c("mocked", fixture, ".no-mistakes.yml"),
            c("unreadable_dir", unknown, ".no-mistakes.yml"),
            c("missing_project", unknown, "missing.yml"),
            c("absent_project", unknown, "absent.yml"),
            c("undefined_match", unknown, "undefined-match.yml"),
            c("undefined_ignore", unknown, "undefined-ignore.yml"),
            c("undefined_spread", unknown, "undefined-spread.yml"),
            c("dynamic_match", unknown, "dynamic-match.yml"),
            c("commonjs_type", unknown, "commonjs-type.yml"),
            c("empty_class", unknown, "empty-class.yml"),
            c("disable_lines", &disabled, "../.no-mistakes.yml"),
        ],
        &[],
        &[],
    );
    let result = &reports["disable_lines"];
    assert_eq!(result["exitCode"], 1);
    let findings = result["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{result}");
    assert_eq!(
        findings[0]["file"],
        "integration-tests/web-api/mocks.test.mts"
    );
    assert_eq!(findings[0]["line"], 4);
}
