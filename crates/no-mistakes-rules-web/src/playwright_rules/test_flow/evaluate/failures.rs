use super::{finding, AnalysisSession, Path, RuleFinding, SourceStore, RULE_ID};
use no_mistakes_core::codebase::check_outcome::CheckFailure;
use no_mistakes_ts_facts::syntax_error::unlocated;

pub(super) fn record_failure(session: &AnalysisSession, file: &Path, line: u32, reason: &str) {
    session.record_check_failure(CheckFailure {
        consumer: RULE_ID.into(),
        file: Some(file.to_owned()),
        property: None,
        message: format!("test on line {line}: {reason}"),
    });
}

pub(super) fn report_failure(
    root: &Path,
    session: &AnalysisSession,
    sources: &SourceStore,
    file: &Path,
    line: u32,
    reason: &str,
    findings: &mut Vec<RuleFinding>,
) {
    // Keep suppression accounting in the ordinary rule-finding path.
    if sources
        .suppressions_for_path(file)
        .and_then(|index| index.matching(RULE_ID, Some(line), true))
        .is_some()
    {
        findings.push(finding(root, file, line, reason));
    } else {
        record_failure(session, file, line, reason);
    }
}

pub(super) fn report_source_failure(
    root: &Path,
    session: &AnalysisSession,
    sources: &SourceStore,
    file: &Path,
    error: &str,
) {
    if sources
        .suppressions_for_path(file)
        .is_some_and(|index| index.matching(RULE_ID, None, true).is_some())
    {
        return;
    }
    session.record_check_failure(CheckFailure {
        consumer: RULE_ID.into(),
        file: Some(no_mistakes_core::playwright::fsutil::relative_string(root, file).into()),
        property: None,
        message: unlocated(error).unwrap_or(error).into(),
    });
}
