use super::super::host::ActionsRuleHost;
use super::{CompiledOptions, RULE_ID};
use crate::step_timeouts::{append_duplicate_allows, check_parsed, yaml::finding};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::read_language_source;
use std::path::Path;
use std::sync::atomic::Ordering;

pub(super) fn check_file(
    host: &impl ActionsRuleHost,
    path: &Path,
    opts: &CompiledOptions,
) -> AnalysisDiagnostics {
    let rel = relative_slash_path(host.root(), path);
    let Some(source) = read_language_source(host, path) else {
        return AnalysisDiagnostics::default();
    };
    if !opts.defer_suppression && host.has_disable_file_comment(&source, RULE_ID) {
        return AnalysisDiagnostics::default();
    }
    let mut diag = match host.parse_loaded_yaml(path, &source, false) {
        Ok(value) => check_parsed(&rel, &source, &value, opts),
        Err(err) => {
            opts.analysis_incomplete.store(true, Ordering::Relaxed);
            let mut out = AnalysisDiagnostics::default();
            out.findings.push(finding(
                &rel,
                err.line,
                format!("{rel}: invalid YAML ({err})"),
                None,
            ));
            out
        }
    };
    append_duplicate_allows(&rel, opts, &mut diag);
    if !opts.defer_suppression {
        host.suppress_for_path(path, &mut diag.findings);
        host.suppress_for_path(path, &mut diag.advisories);
    }
    diag
}
