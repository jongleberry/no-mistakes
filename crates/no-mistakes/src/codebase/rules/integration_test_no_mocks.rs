use no_mistakes_rule_kernel::finding::RuleFinding;
use crate::codebase::ts_source::{byte_offset_to_line, relative_slash_path, VisiblePathSnapshot};
use crate::config::v2::schema::RuleDef;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use rayon::prelude::*;
use regex::Regex;
use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "integration-test-no-mocks";

mod patterns;
mod strings;
mod strip;
mod test_targets;
pub(super) use test_targets::{runner_projects, unknown_projects, unread_vitest_configs};

const DEFAULT_FORBIDDEN_MODULES: &[&str] = &["msw", "nock", "sinon"];

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Options {
    pub(crate) forbidden_modules: Vec<String>,
    #[serde(default)]
    forbidden_calls: Option<serde_yaml::Value>,
}

pub(in crate::codebase::rules) struct CompiledOptions {
    modules: Vec<(String, Regex)>,
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    let snapshot = VisiblePathSnapshot::new(root);
    check_with_files_and_sources(root, config, all_files, &sources, &snapshot)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    snapshot: &VisiblePathSnapshot,
) -> Result<Vec<RuleFinding>> {
    super::selected_files::run_parallel_rule_applications(config, RULE_ID, &|rule| {
        let opts: Options = rule.try_rule_options()?;
        reject_removed_call_options(&opts)?;
        let target_roots = super::target_roots(root, config, rule);
        let skip = super::skip_dir_set(config);
        let files = candidate_files(root, config, all_files, &skip, &target_roots, rule, snapshot);
        let files = super::path_filter::filter_rule_files(root, config, rule, &files)?;
        scan_with_sources(root, &opts, &files, sources)
    })
}

fn candidate_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    skip: &HashSet<&str>,
    target_roots: &[PathBuf],
    rule: &RuleDef,
    snapshot: &VisiblePathSnapshot,
) -> Vec<PathBuf> {
    let test_targets = has_test_target(rule).then(|| test_targets::load(root, config, rule, snapshot));
    all_files
        .iter()
        .filter(|path| {
            let allowed_by_scope = if target_roots.is_empty() {
                !crate::codebase::ts_source::is_under_skipped_dir(root, path, skip)
            } else {
                super::file_allowed_by_roots_and_skip(root, skip, path, target_roots)
            };
            allowed_by_scope
                && test_targets.as_ref().is_none_or(|targets| {
                    test_targets::selected_match(root, config, targets, path)
                })
        })
        .cloned()
        .collect()
}

fn has_test_target(rule: &RuleDef) -> bool {
    !rule.tests.vitest.is_empty() || !rule.tests.playwright.is_empty()
}

fn scan_with_sources(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Vec<RuleFinding>> {
    let compiled = compile_options(opts)?;
    let mut findings: Vec<RuleFinding> = files
        .par_iter()
        .flat_map(|path| check_file_with_sources(root, path, &compiled, sources))
        .collect();
    super::sort_findings(&mut findings);
    Ok(findings)
}

fn reject_removed_call_options(opts: &Options) -> Result<()> {
    if opts.forbidden_calls.is_some() {
        anyhow::bail!(
            "integration-test-no-mocks no longer accepts `options.forbiddenCalls`; configure a `forbidden-calls` application for mock invocations such as `vi.mock` and `vi.spyOn`"
        );
    }
    Ok(())
}

pub(in crate::codebase::rules) fn compile_options(opts: &Options) -> Result<CompiledOptions> {
    let modules: Vec<&str> = if opts.forbidden_modules.is_empty() {
        DEFAULT_FORBIDDEN_MODULES.to_vec()
    } else {
        opts.forbidden_modules.iter().map(String::as_str).collect()
    };

    Ok(CompiledOptions {
        modules: modules
            .into_iter()
            .map(|module| {
                let pattern = patterns::module(module);
                let regex = Regex::new(&pattern).expect("escaped module pattern is valid regex");
                Ok((module.to_string(), regex))
            })
            .collect::<Result<Vec<_>>>()?,
    })
}

fn check_file_with_sources(
    root: &Path,
    path: &Path,
    compiled: &CompiledOptions,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Vec<RuleFinding> {
    let Some(content) = super::read_language_source(sources, path) else {
        return Vec::new();
    };
    let rel = relative_slash_path(root, path);
    let comments_removed = strip::comments_and_regex_literals(&content);
    module_findings(&rel, &comments_removed, &compiled.modules)
}

fn module_findings(
    rel: &str,
    comments_removed: &str,
    modules: &[(String, Regex)],
) -> Vec<RuleFinding> {
    modules
        .iter()
        .flat_map(|(label, regex)| {
            regex
                .find_iter(comments_removed)
                .filter(|matched| {
                    !strings::is_inside_string(comments_removed.as_bytes(), matched.start())
                })
                .map(|matched| RuleFinding { causes: Vec::new(),
                    rule: RULE_ID.to_string(),
                    file: rel.to_string(),
                    line: byte_offset_to_line(comments_removed, matched.start()) as usize,
                    message: format!(
                        "{rel}: integration tests must not use mocking libraries (`{label}`); use real dependencies and test helpers instead"
                    ),
                    import: Some(label.clone()),
                    target: None, uncovered_lines: Vec::new()
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
