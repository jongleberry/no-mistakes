use super::{Policy, RULE_ID};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use crate::codebase::rules::source_access;
use crate::codebase::ts_source::relative_slash_path;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

pub(super) fn check_file(
    root: &Path,
    path: &Path,
    policy: &Policy,
    sources: &SourceStore,
    defer_suppression: bool,
    unanalyzable: Unanalyzable,
) -> Result<AnalysisDiagnostics, Box<RuleFinding>> {
    let source = sources
        .read_source_path(path)
        .map_err(|error| Box::new(source_access::read_failure(root, path, RULE_ID, &error)))?;
    if !defer_suppression && crate::codebase::ts_source::has_disable_file_comment(&source, RULE_ID)
    {
        return Ok(AnalysisDiagnostics::default());
    }
    let value = super::super::parse_yaml(root, path, sources, &source, RULE_ID, false)?;
    let rel = relative_slash_path(root, path);
    let (findings, undecidable) = no_mistakes_rules_actions::env_policy::check_parsed(
        &rel, &source, &value, policy,
    );
    let mut output = AnalysisDiagnostics {
        findings,
        ..Default::default()
    };
    for finding in undecidable {
        output.unanalyzable(unanalyzable, finding);
    }
    if !defer_suppression {
        super::super::super::suppress_rule_findings_with_source(&mut output.findings, &source);
        super::super::super::suppress_rule_findings_with_source(&mut output.advisories, &source);
    }
    Ok(output)
}
