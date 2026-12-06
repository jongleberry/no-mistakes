use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use super::file_diagnostics::{self, InputUncertainty};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_rules_actions::action_timeout_pair::{Options, RULE_ID};
pub(crate) use no_mistakes_rules_actions::action_timeout_pair::{compile_options, CompiledOptions};

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources, false)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    diagnostics_with_files_and_sources(root, config, all_files, sources, defer_suppression)
        .map(|output| output.findings)
}

#[doc(hidden)]
pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let mut opts = compile_options(rule.try_rule_options()?);
        if opts.uses.is_empty() {
            continue;
        }
        if opts.nested_below_step_timeout {
            opts.unanalyzable = config.effective_rule_analysis(rule)?.unanalyzable;
        }
        opts.target_roots = super::target_roots(root, config, rule);
        let skip = super::skip_dir_set(config);
        let files: Vec<PathBuf> = all_files
            .iter()
            .filter(|path| {
                super::file_allowed_by_roots_and_skip(root, &skip, path, &opts.target_roots)
            })
            .cloned()
            .collect();
        let files = super::path_filter::filter_rule_files(root, config, rule, &files)?;
        if files.is_empty() {
            continue;
        }
        let files = super::matching_files(root, &opts.include, &files, &opts.target_roots)?;
        let (mut application, input_failures) =
            scan::scan_files(root, &opts, &files, sources, defer_suppression);
        if let Some(message) = rule
            .message
            .as_ref()
            .filter(|_| opts.nested_below_step_timeout)
        {
            for finding in application
                .findings
                .iter_mut()
                .chain(&mut application.advisories)
            {
                finding.message.clone_from(message);
            }
        }
        diagnostics.append(application);
        diagnostics.append(file_diagnostics::application(
            root,
            sources,
            config,
            rule,
            input_failures,
            defer_suppression,
            InputUncertainty::ReadOrParse,
        )?);
    }
    Ok(super::file_diagnostics::sorted(diagnostics))
}

mod scan;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;