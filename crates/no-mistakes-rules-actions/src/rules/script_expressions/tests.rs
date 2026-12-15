use super::super::tests::{rule_fixture_root, TestActionsHost, TestConfig};
use super::diagnostics_with_files_and_sources;
use crate::script_expressions::RULE_ID;
use no_mistakes_rule_kernel::paths::normalize_path;
use std::path::PathBuf;

fn root() -> PathBuf {
    normalize_path(&rule_fixture_root(RULE_ID).join("unreadable-input"))
}

#[test]
fn unreadable_selected_sources_route_policy_without_reclassifying_expressions() {
    let root = root();
    let files: Vec<_> = [
        ".github/workflows/bad.yml",
        ".github/workflows/collision.yml",
        ".github/actions/local/action.yml",
        "unrelated.yml",
        ".github/workflows/suppressed-file.yml",
        ".github/workflows/suppressed-line.yml",
        ".github/workflows/suppressed-next.yml",
    ]
    .iter()
    .map(|file| root.join(file))
    .collect();
    for prefix in [
        "",
        "collision-",
        "mixed-",
        "composite-",
        "suppressed-",
        "unrelated-",
    ] {
        for (policy, failures, advice) in [("report", 1, 0), ("advise", 0, 1), ("ignore", 0, 0)] {
            let config: TestConfig = serde_yaml::from_str(
                &std::fs::read_to_string(root.join(format!("{prefix}{policy}.yml"))).unwrap(),
            )
            .unwrap();
            let host = TestActionsHost::new(&root, &config);
            let expected = match prefix {
                "collision-" => (1, 0),
                "mixed-" => (failures + 1, advice),
                "suppressed-" | "unrelated-" => (0, 0),
                _ => (failures, advice),
            };
            for deferred in [false, true] {
                let result = diagnostics_with_files_and_sources(&host, &files, deferred).unwrap();
                assert_eq!(
                    (result.findings.len(), result.advisories.len()),
                    if deferred && prefix == "suppressed-" {
                        (failures * 3, advice * 3)
                    } else {
                        expected
                    },
                    "{prefix}{policy} deferred={deferred}"
                );
            }
            assert_eq!(
                host.physical_read_count(),
                if prefix == "mixed-" {
                    2
                } else if prefix == "suppressed-" {
                    3
                } else if prefix == "unrelated-" {
                    0
                } else {
                    1
                }
            );
        }
    }
}

#[test]
fn selected_missing_workflow_reports_io_failure_at_first_line() {
    let root = root();
    let config: TestConfig =
        serde_yaml::from_str(&std::fs::read_to_string(root.join("report.yml")).unwrap()).unwrap();
    let missing_root = root.join("missing-directory");
    let files = vec![missing_root.join(".github/workflows/bad.yml")];
    let host = TestActionsHost::new(&missing_root, &config);
    let result = diagnostics_with_files_and_sources(&host, &files, false).unwrap();
    assert_eq!(result.findings.len(), 1);
    assert_eq!(result.findings[0].line, 1);
    assert!(result.findings[0]
        .message
        .contains("cannot read GitHub Actions source"));
}
