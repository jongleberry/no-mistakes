use crate::check_json_case::case;
use crate::check_json_snapshot::assert_saved_fixture_report;

#[test]
fn go_workspace_check_json_snapshot() {
    let workspace = case(
        "workspace",
        "test-cases/codebase-analysis/go-context/fixture",
        "rule.yml",
    );
    let config = no_mistakes::config::v2::load_v2_config(&workspace.1, Some(&workspace.2)).unwrap();
    assert!(config.tests.go.modules.iter().any(|m| m == "extra"));
    let tags = case(
        "tags",
        "test-cases/codebase-analysis/go-tags/fixture",
        ".no-mistakes.yml",
    );
    let report = assert_saved_fixture_report("go_workspace", &[workspace, tags], &[], &[]);
    assert_eq!(report["workspace"]["exitCode"], 1, "{report}");
}
