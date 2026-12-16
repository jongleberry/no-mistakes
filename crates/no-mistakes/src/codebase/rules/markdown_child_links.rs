use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_rules_quality::markdown_child_links::{compile_groups, RULE_ID};
use no_mistakes_rules_quality::markdown_child_links::{scan, Options};
use std::path::{Path, PathBuf};

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    facts: &super::markdown_facts::MarkdownFactMap,
) -> Result<Vec<RuleFinding>> {
    let markdown = super::markdown_scope::markdown_files(all_files);
    let mut findings = Vec::new();
    for rule in config.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        let groups = compile_groups(&options)?;
        let files = super::path_filter::filter_markdown_rule_files(root, config, rule, &markdown)?;
        findings.extend(scan(root, &files, facts, &groups)?);
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}
