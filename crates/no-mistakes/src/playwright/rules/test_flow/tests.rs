use super::check_prepared;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::config::v2::NoMistakesConfig;
use std::path::Path;

#[test]
fn missing_prepared_inputs_are_a_failure_in_both_check_modes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/playwright-test-flow/fixture");
    let config: NoMistakesConfig = serde_yaml::from_str(include_str!(
        "../../../../../../test-cases/check-runner/playwright-test-flow/fixture/.no-mistakes.yml"
    ))
    .unwrap();
    let session = AnalysisSession::new(None);
    let facts = CheckFactMap::default();
    let sources =
        crate::codebase::ts_source::VisiblePathSnapshot::new(&root).source_store_for(&root);

    let error = check_prepared(&root, &config, &facts, None, None, &session, &sources).unwrap_err();
    assert!(error.to_string().contains("canonical import graph"));

    session.enable_partial_checks();
    let findings = check_prepared(&root, &config, &facts, None, None, &session, &sources).unwrap();
    assert!(findings.is_empty());
    let failures = session.check_failures();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].consumer, super::RULE_ID);
}
