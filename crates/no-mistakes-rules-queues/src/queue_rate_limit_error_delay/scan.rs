use super::evaluate::{Call, Rule};
use super::format::unanalyzable_finding;
use super::host::RateLimitDelayHost;
use super::judge_args::call_arguments;
use super::matching::has_local_value_export_target;
use super::options::Target;
use crate::call_graph::CallSiteView;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_ts_facts::extract::InvocationKind;
use no_mistakes_ts_facts::path_norm::normalize_path;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Inputs for scanning one configured `queue-rate-limit-error-delay` application.
pub struct ScanApplication<'a> {
    pub root: &'a Path,
    pub message_prefix: Option<&'a str>,
    pub policy: Unanalyzable,
    pub targets: &'a [Target],
    pub selected_files: &'a HashSet<PathBuf>,
}

/// Evaluate all resolved call sites in `input.selected_files` through `host`.
pub fn scan<H: RateLimitDelayHost>(input: &ScanApplication<'_>, host: &H) -> AnalysisDiagnostics {
    let ScanApplication {
        root,
        message_prefix,
        policy,
        targets,
        selected_files,
    } = *input;
    let mut diagnostics = AnalysisDiagnostics::default();
    collect_parse_failures(
        root,
        message_prefix,
        policy,
        selected_files,
        host,
        &mut diagnostics,
    );
    let rule = Rule {
        root,
        prefix: message_prefix,
        policy,
        targets,
    };
    for site in host.resolved_call_sites() {
        if !matches!(
            site.invocation(),
            InvocationKind::Construct | InvocationKind::Call
        ) {
            continue;
        }
        let file = normalize_path(site.file());
        if !selected_files.contains(&file) {
            continue;
        }
        let Some(ts_facts) = host.file_facts(&file) else {
            continue;
        };
        let call_args = call_arguments(ts_facts, site.offset());
        let classified = host.classify_site_targets(targets, site);
        rule.evaluate(
            Call {
                source_callee: site.source_callee(),
                line: site.line(),
                invocation: site.invocation(),
                unknown: site.has_unknown_target(),
                imports: ts_facts.imported_bindings,
                file: &file,
                args: call_args,
            },
            classified,
            || has_local_value_export_target(site),
            &mut diagnostics,
        );
    }
    diagnostics
}

fn collect_parse_failures<H: RateLimitDelayHost>(
    root: &Path,
    message_prefix: Option<&str>,
    policy: Unanalyzable,
    selected: &HashSet<PathBuf>,
    host: &H,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let mut files: Vec<&PathBuf> = selected.iter().collect();
    files.sort();
    for file in files {
        let Some(ts_facts) = host.file_facts(file) else {
            continue;
        };
        let reason = ts_facts.parse_error.or(ts_facts.operational_error);
        if let Some(reason) = reason {
            let detail = format!("file could not be parsed: {reason}");
            diagnostics.unanalyzable(
                policy,
                unanalyzable_finding(root, message_prefix, file, 1, None, &detail),
            );
        }
    }
}

#[cfg(test)]
mod tests;
