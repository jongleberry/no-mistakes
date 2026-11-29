use super::{assert_saved_fixture_report, case};

#[test]
fn test_correspondence_reports_invalid_options_and_unresolved_subjects() {
    let root = "test-cases/rules/test-correspondence/contracts";
    let report = assert_saved_fixture_report(
        "test_correspondence_contracts",
        &[
            case("analysis", root, ".no-mistakes.yml"),
            case("invalid-pattern", root, "invalid-pattern.yml"),
            case("invalid-directory", root, "invalid-directory.yml"),
        ],
        &[],
        &[],
    );
    assert_eq!(report["invalid-pattern"]["exitCode"], 2, "{report}");
    assert_eq!(report["invalid-directory"]["exitCode"], 2, "{report}");
    let analysis = &report["analysis"];
    assert_eq!(analysis["exitCode"], 1, "{analysis}");
    let findings = analysis["report"]["rules"].as_array().unwrap();
    let files: std::collections::BTreeSet<_> = findings
        .iter()
        .filter_map(|finding| finding["file"].as_str())
        .collect();
    assert_eq!(
        files,
        std::collections::BTreeSet::from([
            "rust/app/integration/missing.rs",
            "rust/app/src/feature_api_tests.rs",
            "ts/ready.test.ts",
        ]),
        "{analysis}",
    );
}
