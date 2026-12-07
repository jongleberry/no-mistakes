use super::{diagnostics_with_files_and_sources, validate_options, Options, RULE_ID};
use crate::codebase::rules::source_store_for_files;
use crate::codebase::ts_source::discover_files;
use crate::config::v2::NoMistakesConfig;
use std::path::PathBuf;

#[test]
fn diagnostics_scan_unavailable_saved_fixture_and_validate_options() {
    assert!(validate_options(Options::default()).is_err());

    let fixture_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-cache-setup-policy");
    let root = crate::codebase::ts_resolver::normalize_path(&fixture_root.join("fixture/unavailable"));
    let config: NoMistakesConfig = serde_yaml::from_str(
        &std::fs::read_to_string(fixture_root.join("configs/report.yml")).unwrap(),
    )
    .unwrap();
    let files = discover_files(&root, &[]);
    let sources = source_store_for_files(&files);
    let output = diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
    assert_eq!(output.findings.len(), 2);
    assert!(output.findings.iter().all(|row| row.rule == RULE_ID));
    assert!(output
        .findings
        .iter()
        .all(|row| row.target.as_deref() == Some("unanalyzable")));
}
