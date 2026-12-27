use super::*;

#[test]
fn empty_results_records_cli_side_channels() {
    let results = results::empty_results([Some("warning".to_string())]);
    assert!(!results.warnings.is_empty());
    assert!(!results.timings.is_empty());
    assert!(results.react.is_empty());
    assert!(results.queues.is_empty());
    assert!(results.rules.is_empty());
    assert!(results.integration.is_empty());
    assert!(results.codebase.is_empty());
}

#[test]
fn run_all_returns_empty_results_when_no_check_domain_is_configured() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check-runner/empty");

    let results = run_all(root, None, None).unwrap();

    assert!(results.react.is_empty());
    assert!(results.queues.is_empty());
    assert!(results.rules.is_empty());
    assert!(results.integration.is_empty());
    assert!(results.codebase.is_empty());
}
