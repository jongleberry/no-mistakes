use super::*;

#[test]
fn test_correspondence_go_expected_sources_stay_in_the_package_directory() {
    let report = assert_saved_fixture_report(
        "test_correspondence_go_boundary",
        &[
            case(
                "go-variants",
                "test-cases/rules/test-correspondence/go-variants",
                ".no-mistakes.yml",
            ),
            case(
                "go-boundary",
                "test-cases/rules/test-correspondence/go-boundary",
                ".no-mistakes.yml",
            ),
        ],
        &[],
        &[],
    );
    assert_eq!(report["go-variants"]["exitCode"], 0, "{report}");
    let result = &report["go-boundary"];
    assert_eq!(result["exitCode"], 1, "{result}");
    let files: std::collections::BTreeSet<_> = result["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|finding| finding["file"].as_str())
        .collect();
    assert_eq!(
        files,
        std::collections::BTreeSet::from(["app/tests/widget_test.go", "app/widget.go"]),
        "{result}"
    );
}
