use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use crate::codebase::rules::file_diagnostics::{self, InputUncertainty};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub use no_mistakes_rules_actions::env_policy::RULE_ID;
pub(crate) use no_mistakes_rules_actions::env_policy::{compile, Options, Policy};

const DEFAULT_INCLUDE: &[&str] = &[
    ".github/workflows/**/*.yml",
    ".github/workflows/**/*.yaml",
    ".github/actions/**/action.yml",
    ".github/actions/**/action.yaml",
];

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::super::source_store_for_files(all_files);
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

pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut output = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let opts: Options = rule.try_rule_options()?;
        let policy = compile(&opts)?;
        let unanalyzable = config.effective_rule_analysis(rule)?.unanalyzable;
        if policy.required.is_empty() && policy.forbidden.is_empty() {
            continue;
        }
        let roots = super::super::target_roots(root, config, rule);
        let skip = super::super::skip_dir_set(config);
        let files: Vec<PathBuf> = all_files
            .iter()
            .filter(|path| super::super::file_allowed_by_roots_and_skip(root, &skip, path, &roots))
            .cloned()
            .collect();
        let files = super::super::path_filter::filter_rule_files(root, config, rule, &files)?;
        let include: Vec<String> = if opts.include.is_empty() {
            DEFAULT_INCLUDE.iter().map(|p| (*p).to_string()).collect()
        } else {
            opts.include.clone()
        };
        let files = super::super::matching_files(root, &include, &files, &roots)?;
        let chunks: Vec<_> = files
            .par_iter()
            .map(|path| {
                scan::check_file(
                    root,
                    path,
                    &policy,
                    sources,
                    defer_suppression,
                    unanalyzable,
                )
            })
            .collect();
        let mut input_failures = Vec::new();
        for chunk in chunks {
            match chunk {
                Ok(diagnostics) => output.append(diagnostics),
                Err(finding) => input_failures.push(*finding),
            }
        }
        output.append(file_diagnostics::application(
            root,
            sources,
            config,
            rule,
            input_failures,
            defer_suppression,
            InputUncertainty::ReadOrParse,
        )?);
    }
    Ok(file_diagnostics::sorted(output))
}

mod scan;

#[cfg(test)]
mod tests;
