use super::{check_prepared, required_files, NoMistakesConfig, RuleFinding};
use crate::codebase::check_facts::CheckFactPlan;
use anyhow::Result;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

/// Check the selected Vitest configs and config factory modules using the supplied file inventory.
pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::super::source_store_for_files(files);
    let plan = CheckFactPlan {
        vitest_default_exclude_paths: required_files(root, config, files)?,
        lint_suppression_paths: Arc::new(super::super::lint_rule_enforcement::required_files(
            root, config, files,
        )?),
        ..Default::default()
    };
    let facts =
        crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            root,
            plan.vitest_default_exclude_paths
                .iter()
                .chain(plan.lint_suppression_paths.iter())
                .cloned()
                .collect(),
            Vec::new(),
            plan,
            None,
            Arc::clone(&sources),
        );
    let mut findings = check_prepared(root, config, files, Some(&facts), &sources, None, false)?;
    super::super::suppress_rule_findings_with_sources(root, &mut findings, sources.as_ref());
    Ok(findings)
}
