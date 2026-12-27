//! A rule-specific directive takes precedence. Only unresolved parser gaps
//! remaining after that pass are eligible for the shared statement directive.
use super::{
    suppress_domain_findings_with_sources, RuleFinding, SourceStore, SuppressedFinding,
    SuppressionTarget,
};
use no_mistakes::codebase::rules::postgres_unanalyzable_schema::{parse_gap, PARSE_DIRECTIVE};
use std::collections::BTreeSet;

pub(super) fn suppress(
    root: &std::path::Path,
    sources: &SourceStore,
    findings: &mut Vec<RuleFinding>,
    domain: &'static str,
    suppressed: &mut Vec<SuppressedFinding>,
) {
    let mut gaps: Vec<_> = findings.iter().filter(|f| parse_gap(f).is_some()).collect();
    let hidden =
        suppress_domain_findings_with_sources(root, &mut gaps, sources, |f| SuppressionTarget {
            domain,
            rule: PARSE_DIRECTIVE,
            file: &f.file,
            line: Some(f.line),
            reason: &f.message,
            identity: None,
        });
    if hidden.is_empty() {
        return;
    }
    // Preserve the ordering of all other diagnostics, including real
    // violations on a line with more than one SQL statement.
    let lines: BTreeSet<_> = hidden.iter().map(|f| (f.file.as_str(), f.line)).collect();
    findings
        .retain(|f| !lines.contains(&(f.file.as_str(), Some(f.line))) || parse_gap(f).is_none());
    suppressed.extend(hidden);
}
