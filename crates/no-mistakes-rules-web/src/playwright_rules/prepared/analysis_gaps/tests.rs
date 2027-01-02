use super::record_execution_analysis_gaps;
use crate::playwright_rules::PLAYWRIGHT_TEST_FLOW;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_invocation::RepoPath;
use std::path::Path;

#[test]
fn interrupted_execution_marks_the_prepared_flow_scope() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(&RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../test-cases/check-runner/playwright-test-flow/fixture",
    ));
    let config: NoMistakesConfig = serde_yaml::from_str(include_str!(
        "../../../../../../test-cases/check-runner/playwright-test-flow/fixture/.no-mistakes.yml"
    ))
    .unwrap();
    let prepared = crate::playwright_rules::prepare(&root, None, &config)
        .unwrap()
        .unwrap();
    let session = AnalysisSession::new(None);
    record_execution_analysis_gaps(&prepared, &root, &session);
    let gaps = session.check_file_analysis_gaps();
    assert!(gaps.contains(&(
        PLAYWRIGHT_TEST_FLOW.into(),
        RepoPath::resolve_os_path(&root, "e2e/named-suites.spec.ts"),
    )));
    assert!(!gaps.contains(&(
        PLAYWRIGHT_TEST_FLOW.into(),
        RepoPath::resolve_os_path(&root, "other/outside.spec.ts"),
    )));
}
