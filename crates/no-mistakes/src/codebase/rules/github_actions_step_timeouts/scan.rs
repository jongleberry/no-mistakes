use super::{CompiledOptions, RULE_ID};
use crate::codebase::rules::analysis_policy::AnalysisDiagnostics;
use no_mistakes_rules_actions::step_timeouts::{append_duplicate_allows, check_parsed, yaml::finding};
use std::path::Path;

pub(super) fn check_file(
    root: &Path,
    path: &Path,
    opts: &CompiledOptions,
    sources: &crate::codebase::ts_source::SourceStore,
) -> AnalysisDiagnostics {
    let rel = crate::codebase::ts_source::relative_slash_path(root, path);
    let Some(source) = super::super::read_language_source(sources, path) else {
        return AnalysisDiagnostics::default();
    };
    if !opts.defer_suppression
        && crate::codebase::ts_source::has_disable_file_comment(&source, RULE_ID)
    {
        return AnalysisDiagnostics::default();
    }
    let mut diag = match sources.parse_loaded_yaml(path, &source, false) {
        Ok(value) => check_parsed(&rel, &source, &value, opts),
        Err(err) => {
            let mut out = AnalysisDiagnostics::default();
            out.findings.push(finding(
                &rel,
                err.line(),
                format!("{rel}: invalid YAML ({err})"),
                None,
            ));
            out
        }
    };
    append_duplicate_allows(&rel, opts, &mut diag);
    if !opts.defer_suppression {
        super::super::suppress_rule_findings_for_path(sources, path, &mut diag.findings);
        super::super::suppress_rule_findings_for_path(sources, path, &mut diag.advisories);
    }
    diag
}
