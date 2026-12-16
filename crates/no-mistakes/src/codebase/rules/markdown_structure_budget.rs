use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use crate::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};
use no_mistakes_rules_quality::markdown_structure_budget::{evaluate};
pub use no_mistakes_rules_quality::markdown_structure_budget::{Options, RULE_ID};

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: &super::markdown_facts::MarkdownFactMap,
) -> Result<Vec<RuleFinding>> {
    let markdown = super::markdown_scope::markdown_files(files);
    let mut findings = Vec::new();
    for rule in config.rule_applications(RULE_ID) {
        let opts: Options = rule.try_rule_options()?;
        let targets =
            super::path_filter::filter_markdown_rule_files(root, config, rule, &markdown)?;
        let scope_roots = super::markdown_scope::scope_roots(root, config, rule);
        findings.extend(evaluate(root, &opts, &targets, &scope_roots, files, facts)?);
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "markdown_structure_budget/tests.rs"]
mod tests;
