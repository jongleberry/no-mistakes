use super::*;
use no_mistakes::codebase::analysis_session::AnalysisSession;
use no_mistakes::invocation::{check_timeout, install_test_deadline};
use std::time::Duration;

#[test]
fn expired_discovery_deadline_stops_the_check_at_that_phase() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check-runner/empty");
    let session = AnalysisSession::new(no_mistakes::diagnostics::current());
    let checked = super::super::run(
        &session,
        root,
        (None, None),
        false,
        false,
        AnalysisOptions::default(),
        (
            || {
                let _deadline = install_test_deadline(Duration::ZERO)?;
                check_timeout()
            },
            no_mistakes::check_ratchet::BaselineWriteMode::ReadOnly,
        ),
    );
    let error = checked
        .err()
        .expect("discovery deadline must stop the check");
    assert_eq!(
        no_mistakes::invocation::timeout_exit_code(&error),
        Some(124)
    );
}
