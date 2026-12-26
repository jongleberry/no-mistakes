use super::super::super::host::ActionsRuleHost;
use super::super::parse_yaml;
use super::{Policy, RULE_ID};
use crate::env_policy::{check_parsed_with_files, unused::TrackedFiles};
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::read_failure;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

pub(super) fn check_file(
    host: &impl ActionsRuleHost,
    path: &Path,
    policy: &Policy,
    defer_suppression: bool,
    unanalyzable: Unanalyzable,
    tracked_paths: &BTreeSet<String>,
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
    let tracked = HostTracked {
        host,
        paths: tracked_paths,
    };
    let (findings, undecidable) =
        check_parsed_with_files(&rel, &source, &value, policy, Some(&tracked));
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

struct HostTracked<'a, H: ActionsRuleHost> {
    host: &'a H,
    paths: &'a BTreeSet<String>,
}

impl<H: ActionsRuleHost> TrackedFiles for HostTracked<'_, H> {
    fn read(&self, path: &str) -> Option<Arc<str>> {
        if !self.paths.contains(path) {
            return None;
        }
        // Callers record `None` via `scan.hide(...)`, routed through `options.unanalyzable`.
        // ast-grep-ignore: no-discarded-source-read
        self.host
            .read_source_path(&self.host.resolve_path(Path::new(path)))
            .ok()
    }
}
