use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use crate::config::v2::schema::RuleDef;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use regex::Regex;
use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "integration-test-no-mocks";

mod patterns;
mod scan;
mod strings;
mod strip;
mod test_targets;
use scan::check_file_with_sources;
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
    sources: &SourceStore,
    snapshot: &VisiblePathSnapshot,
) -> Result<Vec<RuleFinding>> {
    diagnostics_prepared(root, config, all_files, sources, snapshot, None, false)
        .map(|output| output.findings)
}

#[doc(hidden)]
pub fn diagnostics_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    snapshot: &VisiblePathSnapshot,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    if let Some(session) = session {
        if let Some(unread) = unread_vitest_configs(config) {
            super::vitest_project_catalog::record_unresolved_vitest_projects(
                session, RULE_ID, unread,
            );
        }
    }
    let outputs: Result<Vec<AnalysisDiagnostics>> = config
        .rule_applications(RULE_ID)
        .into_par_iter()
        .map(|rule| {
            let opts: Options = rule.try_rule_options()?;
            reject_removed_call_options(&opts)?;
            let target_roots = super::target_roots(root, config, rule);
            let skip = super::skip_dir_set(config);
            let files =
                candidate_files(root, config, all_files, &skip, &target_roots, rule, snapshot);
            let files = super::path_filter::filter_rule_files(root, config, rule, &files)?;
            let findings = scan_with_sources(root, &opts, &files, sources, session)?;
            super::file_diagnostics::application(
                root,
                sources,
                config,
                rule,
                findings,
                defer_suppression,
                super::file_diagnostics::InputUncertainty::Read,
            )
        })
        .collect();
    let mut diagnostics = AnalysisDiagnostics::default();
    for output in outputs? {
        diagnostics.append(output);
    }
    Ok(super::file_diagnostics::sorted(diagnostics))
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
    let test_targets =
        has_test_target(rule).then(|| test_targets::load(root, config, rule, snapshot));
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
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
) -> Result<Vec<RuleFinding>> {
    let compiled = compile_options(opts)?;
    let mut findings: Vec<RuleFinding> = files
        .par_iter()
        .flat_map(|path| check_file_with_sources(root, path, &compiled, sources, session))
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

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
