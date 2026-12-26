//! Ensure every tracked TypeScript project is registered in CI and local checks.
//!
//! The evaluator lives in `no-mistakes-rules-tsconfig-gate` and is supplied by
//! the installed `RuleSet`.

use crate::codebase::ci_workflows::ParsedWorkflowSet;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::schema::{NoMistakesConfig, RuleDef};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "tsconfig-gate-coverage";

#[doc(hidden)]
pub type ProjectSourceInputs = BTreeMap<String, BTreeSet<String>>;

/// Request-owned inputs supplied by the aggregate check runner.
#[doc(hidden)]
pub struct PreparedInputs<'a> {
    pub tracked_paths: &'a [PathBuf],
    pub workflows: &'a ParsedWorkflowSet,
    pub project_source_inputs: &'a ProjectSourceInputs,
    pub sources: &'a SourceStore,
    pub config_path: Option<&'a Path>,
}

#[doc(hidden)]
pub trait TsconfigGateHooks: Send + Sync {
    fn is_tsconfig_path(&self, path: &str) -> bool;
    fn tracked_tsconfigs(&self, root: &Path, tracked_paths: &[PathBuf]) -> Vec<String>;
    fn validate_options(&self, rule: &RuleDef) -> Result<()>;
    fn check_with_prepared(
        &self,
        root: &Path,
        config: &NoMistakesConfig,
        prepared: PreparedInputs<'_>,
    ) -> Result<Vec<RuleFinding>>;
}

fn hooks() -> &'static dyn TsconfigGateHooks {
    super::rule_set::installed().tsconfig_gate_coverage
}

pub fn is_tsconfig_path(path: &str) -> bool {
    hooks().is_tsconfig_path(path)
}

pub(crate) fn validate_options(rule: &RuleDef) -> Result<()> {
    hooks().validate_options(rule)
}

pub(crate) fn check_with_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    prepared: PreparedInputs<'_>,
) -> Result<Vec<RuleFinding>> {
    hooks().check_with_prepared(root, config, prepared)
}

#[doc(hidden)]
pub fn prepare_project_source_inputs(
    root: &Path,
    tracked_paths: &[PathBuf],
    sources: &SourceStore,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
) -> ProjectSourceInputs {
    let tracked = hooks().tracked_tsconfigs(root, tracked_paths);
    let config_paths = tracked
        .iter()
        .map(|path| crate::config::resolve(root, Path::new(path)))
        .collect::<Vec<_>>();
    let membership = crate::codebase::ts_resolver::TsConfigCatalog::project_source_membership(
        root,
        &config_paths,
        tracked_paths,
        sources,
        workspace,
    );
    tracked
        .into_iter()
        .map(|config| {
            let absolute = crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(
                root,
                Path::new(&config),
            ));
            let mut inputs = membership
                .get(&absolute)
                .into_iter()
                .flat_map(|paths| paths.iter())
                .map(|path| relative_slash_path(root, path))
                .collect::<BTreeSet<_>>();
            if inputs.is_empty() {
                inputs.insert(config.clone());
            }
            (config, inputs)
        })
        .collect()
}

#[doc(hidden)]
pub fn host_config_file(root: &Path, path: Option<&Path>) -> String {
    diagnostics::config_file(root, path)
}

#[doc(hidden)]
pub fn host_annotate(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    sources: &SourceStore,
    config_file: &str,
    findings: &mut [RuleFinding],
) {
    diagnostics::annotate(root, config, rule, sources, config_file, findings);
}

#[doc(hidden)]
pub fn host_selected_rule_files(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    paths: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<PathBuf>> {
    super::selected_rule_files_with_sources(root, config, rule, paths, sources)
}

#[doc(hidden)]
pub fn host_missing_file_findings(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    sources: &SourceStore,
    option_key: &str,
    entries: impl Iterator<Item = (String, String)>,
) -> Vec<RuleFinding> {
    super::allow_audit::missing_file_findings(root, config, rule, sources, option_key, entries)
}

#[doc(hidden)]
pub fn host_sort_findings(findings: &mut Vec<RuleFinding>) {
    super::sort_findings(findings);
}

mod diagnostics;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
