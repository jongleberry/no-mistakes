use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use crate::codebase::config::InferredRoots;
use crate::codebase::ts_resolver::TsConfigCatalog;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::NoMistakesConfig, Effort};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "require-storybook-stories";

#[doc(hidden)]
pub struct PreparedStorybookCheck<'a> {
    pub root: &'a Path,
    pub config: &'a NoMistakesConfig,
    pub prepared_tsconfig_catalog: &'a TsConfigCatalog,
    pub shared: &'a CheckFactMap,
    pub inferred_roots: Option<&'a InferredRoots>,
    pub session: &'a AnalysisSession,
    pub defer_suppression: bool,
    pub sources: &'a SourceStore,
}

/// Catalog roots explicitly selected by Storybook rule applications.
#[doc(hidden)]
pub fn configured_project_roots(root: &Path, config: &NoMistakesConfig) -> Vec<PathBuf> {
    let mut roots = config
        .rule_applications(RULE_ID)
        .iter()
        .flat_map(|rule| rule.projects.iter())
        .filter_map(|name| config.projects.get(name))
        .map(|project| {
            project
                .root
                .as_deref()
                .map(|path| crate::config::resolve(root, Path::new(path)))
                .unwrap_or_else(|| root.to_path_buf())
        })
        .collect::<Vec<_>>();
    roots.sort();
    roots.dedup();
    roots
}

/// Add Storybook demand without clearing another consumer's explicit projection.
#[doc(hidden)]
pub fn configure_effort_plan(config: &NoMistakesConfig, plan: &mut CheckFactPlan) -> Result<()> {
    for rule in config.rule_applications(RULE_ID) {
        plan.dynamic_imports |= config.effective_rule_analysis(rule)?.effort == Effort::Max;
    }
    Ok(())
}

#[doc(hidden)]
pub fn prepare_low_config(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Option<NoMistakesConfig>> {
    crate::codebase::rule_analysis_hooks::prepare_requested_rule_config(
        root, RULE_ID, config, files, sources,
    )
}

#[doc(hidden)]
pub fn authorize_configured_sources(
    root: &Path,
    config: &NoMistakesConfig,
    sources: &SourceStore,
) {
    (super::rule_set::web().storybook_authorize_configured_sources)(
        root,
        config,
        &configured_project_roots(root, config),
        sources,
    );
}

pub(crate) fn configured_story_files(
    root: &Path,
    files: &[PathBuf],
    config: &NoMistakesConfig,
    sources: &SourceStore,
) -> Result<BTreeSet<PathBuf>> {
    (super::rule_set::web().storybook_configured_story_files)(root, files, config, sources)
}

pub(crate) fn check_with_prepared_facts_for_aggregate(
    input: PreparedStorybookCheck<'_>,
) -> Result<AnalysisDiagnostics> {
    (super::rule_set::web().storybook_check_prepared)(input)
}

pub fn check(
    root: &Path,
    config: &NoMistakesConfig,
    tsconfig_path: Option<&Path>,
) -> Result<Vec<RuleFinding>> {
    (super::rule_set::web().storybook_check_standalone)(root, config, tsconfig_path)
}
