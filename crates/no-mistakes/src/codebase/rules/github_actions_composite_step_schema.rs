use crate::codebase::ts_source::{discover_files, relative_slash_path};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_rules_actions::composite_step_schema::{
    check_source, CompiledOptions as InnerCompiledOptions, Options, DEFAULT_INCLUDE, RULE_ID,
};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

struct CompiledOptions {
    defer_suppression: bool,
    include: Vec<String>,
    inner: InnerCompiledOptions,
}

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    let files = discover_files(&root, &config.filesystem.skip_directories);
    check_with_files(&root, config, &files)
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    super::check_with_borrowed_source_store(root, config, all_files, check_with_files_and_sources)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Vec<RuleFinding>> {
    check_with_files_and_sources_deferred(root, config, all_files, sources, false)
}

pub(crate) fn check_with_files_and_sources_deferred(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    super::run_selected_workflow_rule(
        super::SourcedRuleContext::new(root, config, all_files, sources),
        RULE_ID,
        |mut opts: Options| {
            let include =
                super::configured_includes(std::mem::take(&mut opts.include), DEFAULT_INCLUDE);
            CompiledOptions {
                defer_suppression,
                include,
                inner: no_mistakes_rules_actions::composite_step_schema::compile_options(opts),
            }
        },
        |opts| &opts.include,
        scan_files,
    )
}

fn scan_files(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
) -> Vec<RuleFinding> {
    crate::perf_trace::trace("github-actions-composite-step-schema.scan-files", || {
        files
            .par_iter()
            .flat_map(|path| check_file(root, path, opts, sources))
            .collect()
    })
}

fn check_file(
    root: &Path,
    path: &Path,
    opts: &CompiledOptions,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Vec<RuleFinding> {
    crate::perf_trace::trace("github-actions-composite-step-schema.scan", || {
        let rel = relative_slash_path(root, path);
        let Some(source) = super::read_language_source(sources, path) else {
            return Vec::new();
        };
        if !opts.defer_suppression
            && crate::codebase::ts_source::has_disable_file_comment(&source, RULE_ID)
        {
            return Vec::new();
        }
        let mut findings = check_source(&rel, &source, &opts.inner);
        if !opts.defer_suppression {
            super::suppress_rule_findings_for_path(sources, path, &mut findings);
        }
        findings
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod deferred_tests;
