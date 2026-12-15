use super::{finding, AnalysisSession, Path, RuleFinding, SourceStore, RULE_ID};
use crate::codebase::check_outcome::CheckFailure;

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
    let parser_prefix = format!("parsing {}: ", file.display());
    session.record_check_failure(CheckFailure {
        consumer: RULE_ID.into(),
        file: Some(crate::playwright::fsutil::relative_string(root, file).into()),
        property: None,
        message: error.strip_prefix(&parser_prefix).unwrap_or(error).into(),
    });
}
