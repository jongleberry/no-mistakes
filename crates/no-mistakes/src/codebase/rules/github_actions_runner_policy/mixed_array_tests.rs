use super::{RULE_ID, diagnostics_with_files_and_sources};
use crate::codebase::ts_source::{FileInventory, SourceStore};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::sync::Arc;

fn scan_fixture(name: &str) -> AnalysisDiagnostics {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join(name);
    let files = vec![root.join(".github/workflows/ci.yml")];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let config = serde_yaml::from_str(&std::fs::read_to_string(root.join("config.yml")).unwrap())
        .unwrap();
    diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap()
}

#[test]
fn scalar_matrix_restrictions_survive_a_suppressed_array_row() {
    let diagnostics = scan_fixture("mixed-array-suppressed");
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    let finding = &diagnostics.findings[0];
    assert_eq!(finding.line, 9);
    assert!(finding.message.contains("must not declare `services`"));
}

#[test]
fn mixed_matrix_arrays_remain_blocking_for_direct_and_wrapped_runs_on_under_ignore() {
    let diagnostics = scan_fixture("mixed-array-wrappers");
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
