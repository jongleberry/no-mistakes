use super::{diagnostics_with_files_and_sources, RULE_ID};
use crate::codebase::ts_source::{FileInventory, SourceStore};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::sync::Arc;

fn scan_fixture(name: &str, config_file: &str) -> AnalysisDiagnostics {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join(name);
    let files = vec![root.join(".github/workflows/ci.yml")];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let config =
        serde_yaml::from_str(&std::fs::read_to_string(root.join(config_file)).unwrap()).unwrap();
    diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap()
}

#[test]
fn scalar_matrix_restrictions_survive_a_suppressed_array_row() {
    let diagnostics = scan_fixture("mixed-array-suppressed", "config.yml");
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    let finding = &diagnostics.findings[0];
    assert_eq!(finding.line, 9);
    assert!(finding.message.contains("must not declare `services`"));
}

#[test]
fn mixed_matrix_arrays_remain_blocking_for_direct_and_wrapped_runs_on_under_ignore() {
    let diagnostics = scan_fixture("mixed-array-wrappers", "config.yml");
    let targets = |message: &str| {
        diagnostics
            .findings
            .iter()
            .filter(|finding| finding.message.contains(message))
            .map(|finding| finding.target.as_deref().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(targets("uses a `runs-on` array"), ["direct", "wrapped"]);
    let known_jobs = ["direct", "wrapped", "scalar-direct", "scalar-wrapped"];
    assert_eq!(targets("must not declare `services`"), known_jobs);
    assert_eq!(targets("disallowed runner label"), known_jobs);
}

#[test]
fn mapped_runner_labels_report_extra_field_uncertainty() {
    let diagnostics = scan_fixture("mixed-array-wrappers", "config-advise.yml");
    assert_eq!(diagnostics.advisories.len(), 1);
    assert_eq!(
        diagnostics.advisories[0].target.as_deref(),
        Some("scalar-wrapped")
    );
    assert!(diagnostics.advisories[0]
        .message
        .contains("`runs-on` uses a mapping"));
    assert!(diagnostics.findings.iter().any(|finding| {
        finding.target.as_deref() == Some("scalar-wrapped")
            && finding.message.contains("disallowed runner label")
    }));
}
