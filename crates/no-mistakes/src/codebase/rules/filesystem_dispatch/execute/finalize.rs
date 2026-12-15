use super::{
    rules::{RUST_MAX_LINES_PER_FILE, RUST_NO_INLINE_ALLOWS, RUST_NO_INLINE_TESTS},
    suppress_rule_findings_with_sources_except, Path, RuleFinding,
};

pub(super) fn findings(findings: &mut Vec<RuleFinding>) {
    findings.sort();
    findings.dedup_by(|left, right| {
        left == right
            && !crate::codebase::postgres::PREPARED_EMBEDDED_SQL_RULE_IDS
                .contains(&left.rule.as_str())
    });
}

pub(super) fn suppress_and_finalize(
    root: &Path,
    findings: &mut Vec<RuleFinding>,
    sources: &crate::codebase::ts_source::SourceStore,
    defer_suppression: bool,
) {
    if !defer_suppression {
        suppress_rule_findings_with_sources_except(
            root,
            findings,
            sources,
            &[
                RUST_MAX_LINES_PER_FILE,
                RUST_NO_INLINE_TESTS,
                RUST_NO_INLINE_ALLOWS,
                crate::codebase::rules::TEST_NO_LIVE_REPOSITORY_SCAN,
            ],
        );
    }
    self::findings(findings);
}
