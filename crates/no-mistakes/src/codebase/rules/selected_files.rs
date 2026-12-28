use super::RuleFinding;
use crate::codebase::ts_source::discover_files;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use rayon::prelude::*;
use serde::de::DeserializeOwned;
use std::path::{Path, PathBuf};

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod sql_entrypoint_parity_tests;

mod scope;
pub(crate) use scope::*;
#[doc(hidden)]
pub use scope::{
    coverage_scope, rule_scope_files_with_roots, select_with_scope, selected_rule_files,
    selected_rule_files_matching_with_sources, selected_rule_files_with_sources,
};

/// Standalone rule entry points discover each configured target before filtering.
pub(crate) fn discovered_rule_files(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
) -> Result<Vec<PathBuf>> {
    let target_roots = super::target_roots(root, config, rule);
    let files: Vec<PathBuf> = target_roots
        .iter()
        .flat_map(|target| discover_files(target, &config.filesystem.skip_directories))
        .collect();
    super::path_filter::filter_rule_files(root, config, rule, &files)
}

#[doc(hidden)]
pub fn run_parallel_rule_applications(
    config: &NoMistakesConfig,
    rule_id: &str,
    check: &(dyn Fn(&RuleDef) -> Result<Vec<RuleFinding>> + Sync),
) -> Result<Vec<RuleFinding>> {
    let groups: Result<Vec<_>> = config
        .rule_applications(rule_id)
        .into_par_iter()
        .map(check)
        .collect();
    let mut findings = groups?.into_iter().flatten().collect();
    super::sort_findings(&mut findings);
    Ok(findings)
}

pub(crate) struct AuditedRuleContext<'a> {
    pub(crate) rule: &'a RuleDef,
    pub(crate) files: Vec<PathBuf>,
    pub(crate) audit: super::allow_audit::AllowAudit,
    pub(crate) scope: super::allow_audit::CheckedScope,
}

pub(crate) fn check_complete_standalone(
    root: &Path,
    config: &NoMistakesConfig,
    check: impl FnOnce(
        &Path,
        &NoMistakesConfig,
        &[PathBuf],
        &crate::codebase::ts_source::SourceStore,
    ) -> Result<Vec<RuleFinding>>,
) -> Result<Vec<RuleFinding>> {
    let files = discover_files(root, &config.filesystem.skip_directories);
    let sources = super::source_access::complete_source_store_for_files(&files);
    check(root, config, &files, &sources)
}

pub(crate) fn run_audited_rule_applications<O: DeserializeOwned + Default>(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    (rule_id, allow_option): (&str, &str),
    allow_count: impl Fn(&O) -> usize + Sync,
    check: impl Fn(&O, AuditedRuleContext<'_>) -> Result<Vec<RuleFinding>> + Sync,
) -> Result<Vec<RuleFinding>> {
    run_parallel_rule_applications(config, rule_id, &|rule| {
        let opts: O = rule.try_rule_options()?;
        let files =
            super::selected_rule_files_with_sources(root, config, rule, all_files, sources)?;
        let audit = super::allow_audit::AllowAudit::new_files(
            root,
            config,
            rule,
            Some(sources),
            allow_option,
            allow_count(&opts),
        );
        let scope = super::allow_audit::CheckedScope::new(root, Some(sources), &files);
        check(
            &opts,
            AuditedRuleContext {
                rule,
                files,
                audit,
                scope,
            },
        )
    })
}

/// Run a filesystem-only rule over either standalone discovery or a prepared inventory.
pub(crate) fn run_filesystem_rule<O: DeserializeOwned + Default + Send>(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: Option<&[PathBuf]>,
    rule_id: &str,
    scan: impl Fn(&Path, &O, &[PathBuf]) -> Result<Vec<RuleFinding>> + Send + Sync,
) -> Result<Vec<RuleFinding>> {
    run_parallel_rule_applications(config, rule_id, &|rule| {
        let options: O = rule.try_rule_options()?;
        let files = match all_files {
            Some(all_files) => selected_rule_files(root, config, rule, all_files)?,
            None => discovered_rule_files(root, config, rule)?,
        };
        scan(root, &options, &files)
    })
}

pub(crate) fn check_indexed_standalone(
    root: &Path,
    config: &NoMistakesConfig,
    check: impl FnOnce(&Path, &NoMistakesConfig, &[PathBuf]) -> Result<Vec<RuleFinding>>,
) -> Result<Vec<RuleFinding>> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    let files = discover_files(&root, &config.filesystem.skip_directories);
    let files: Vec<_> = files
        .into_iter()
        .filter(|path| crate::codebase::dependencies::extract::is_indexable(path))
        .collect();
    check(&root, config, &files)
}

pub(crate) fn configured_includes(include: Vec<String>, defaults: &[&str]) -> Vec<String> {
    if include.is_empty() {
        defaults
            .iter()
            .map(|pattern| (*pattern).to_string())
            .collect()
    } else {
        include
    }
}

pub(crate) fn check_sourced_standalone(
    root: &Path,
    config: &NoMistakesConfig,
    check: impl FnOnce(&Path, &NoMistakesConfig, &[PathBuf]) -> Result<Vec<RuleFinding>>,
) -> Result<Vec<RuleFinding>> {
    let files = discover_files(root, &config.filesystem.skip_directories);
    check(root, config, &files)
}

pub(crate) fn check_sourced_diagnostics_standalone(
    root: &Path,
    config: &NoMistakesConfig,
    run: impl Fn(
        &Path,
        &NoMistakesConfig,
        &[PathBuf],
        &crate::codebase::ts_source::SourceStore,
        bool,
    ) -> Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics>,
) -> Result<Vec<RuleFinding>> {
    check_sourced_standalone(root, config, |root, config, files| {
        super::check_with_borrowed_source_store(
            root,
            config,
            files,
            |root, config, files, sources| {
                run(root, config, files, sources, false).map(|output| output.findings)
            },
        )
    })
}

pub(crate) struct RuleGlobFilter {
    include: super::path_filter::GlobMatcher,
    exclude: super::path_filter::GlobMatcher,
}

impl RuleGlobFilter {
    pub(crate) fn new(rule_id: &str, include: &[String], exclude: &[String]) -> Result<Self> {
        Ok(Self {
            include: super::path_filter::GlobMatcher::new(include, &format!("{rule_id} include"))?,
            exclude: super::path_filter::GlobMatcher::new(exclude, &format!("{rule_id} exclude"))?,
        })
    }

    pub(crate) fn includes(&self, rel: &str) -> bool {
        (self.include.is_empty() || self.include.is_match(rel))
            && (self.exclude.is_empty() || !self.exclude.is_match(rel))
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod entrypoint_parity_tests;
