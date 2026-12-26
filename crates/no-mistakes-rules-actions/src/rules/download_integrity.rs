use super::file_diagnostics::{application, finish_diagnostics, prefix_diagnostics};
use super::host::{ActionsRuleHost, FileSelection, SelectedRuleFiles};
use super::workflow_files::{gha_kind, parse_yaml, read_workflow_source};
use crate::download_integrity::{
    check_shell, check_workflow, compile_hosts, Options, Policy, RULE_ID,
};
use anyhow::Result;
use no_mistakes_rule_kernel::config::analysis_policy::Effort;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, InputUncertainty};
use no_mistakes_rule_kernel::path_filter::GlobMatcher;
use no_mistakes_rule_kernel::paths::{normalize_discovery_path, relative_slash_path};
use no_mistakes_rule_kernel::source_access::read_language_source;
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[cfg(test)]
mod effort_tests;
#[cfg(test)]
mod tests;

pub fn diagnostics_with_files_and_sources(
    host: &impl ActionsRuleHost,
    files: &[PathBuf],
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let root = host.root();
    let mut diagnostics = AnalysisDiagnostics::default();
    for rule in host.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        let SelectedRuleFiles { files, roots } =
            host.select_rule_files(rule, files, FileSelection::default())?;
        let analysis = host.effective_rule_analysis(rule)?;
        let hosts = compile_hosts(&options)?;
        let policy = Policy {
            hosts: &hosts,
            helpers: &options.download_helpers,
            low: (analysis.effort == Effort::Low).then_some(analysis.unanalyzable),
            unanalyzable: analysis.unanalyzable,
            strict: options.strict_sequencing,
            skip_scope: options.skip_annotation_scope,
        };
        let includes = GlobMatcher::new(
            &options.shell_source_include,
            &format!("{RULE_ID} shellSourceInclude"),
        )?;
        let indexes = if includes.is_empty() {
            Vec::new()
        } else {
            host.git_index_paths_for(&roots)
        };
        let chunks: Vec<_> = files
            .par_iter()
            .filter_map(|path| {
                let rel = relative_slash_path(root, path);
                let kind = gha_kind(&rel);
                if kind.is_none() && !(includes.is_match(&rel) && indexed(&indexes, path)) {
                    return None;
                }
                if let Some(action) = kind {
                    return Some(
                        read_workflow_source(host, path, RULE_ID).and_then(|content| {
                            parse_yaml(host, path, &content, RULE_ID, true).map(|value| {
                                check_workflow(&rel, &content, &value, action, &policy)
                            })
                        }),
                    );
                }
                let content = read_language_source(host, path)?;
                Some(Ok(check_shell(&rel, &content, &policy)))
            })
            .collect();
        let mut input_failures = Vec::new();
        for chunk in chunks {
            match chunk {
                Ok(mut output) => {
                    prefix_diagnostics(rule, &mut output);
                    diagnostics.append(output);
                }
                Err(finding) => input_failures.push(*finding),
            }
        }
        diagnostics.append(application(
            host,
            rule,
            input_failures,
            defer_suppression,
            InputUncertainty::ReadOrParse,
        )?);
    }
    Ok(finish_diagnostics(host, diagnostics, defer_suppression))
}

/// Index entries are normalized, but inventory paths can mix separators on
/// Windows (`dir\scripts/x.sh`), so normalize before the exact probe.
pub fn indexed(indexes: &[Arc<Vec<PathBuf>>], path: &Path) -> bool {
    let path = normalize_discovery_path(path);
    indexes.iter().any(|index| {
        index
            .binary_search_by(|entry| entry.as_os_str().cmp(path.as_os_str()))
            .is_ok()
    })
}
