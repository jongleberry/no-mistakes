use super::super::super::host::ActionsRuleHost;
use super::super::parse_yaml;
use super::{Policy, RULE_ID};
use crate::env_policy::check_parsed;
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::read_failure;
use std::path::Path;

pub(super) fn check_file(
    host: &impl ActionsRuleHost,
    path: &Path,
    policy: &Policy,
    defer_suppression: bool,
    unanalyzable: Unanalyzable,
) -> Result<AnalysisDiagnostics, Box<RuleFinding>> {
    let root = host.root();
    let source = host
        .read_source_path(path)
        .map_err(|error| Box::new(read_failure(root, path, RULE_ID, &error)))?;
    if !defer_suppression && host.has_disable_file_comment(&source, RULE_ID) {
        return Ok(AnalysisDiagnostics::default());
    }
    let value = parse_yaml(host, path, &source, RULE_ID, false)?;
    let rel = relative_slash_path(root, path);
    let (findings, undecidable) = check_parsed(&rel, &source, &value, policy);
    let mut output = AnalysisDiagnostics {
        findings,
        ..Default::default()
    };
    for finding in undecidable {
        output.unanalyzable(unanalyzable, finding);
    }
    if !defer_suppression {
        host.suppress_with_source(&mut output.findings, &source);
        host.suppress_with_source(&mut output.advisories, &source);
    }
    Ok(output)
}
