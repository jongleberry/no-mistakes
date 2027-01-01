use anyhow::Result;
use no_mistakes_core::codebase::rules::{path_filter, sort_findings};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::markdown_child_links::{compile_groups, scan, Options, RULE_ID};
use no_mistakes_rules_quality::markdown_facts::MarkdownFactMap;
use std::any::Any;
use std::path::{Path, PathBuf};

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    facts: &(dyn Any + Send + Sync),
) -> Result<Vec<RuleFinding>> {
    let facts = facts
        .downcast_ref::<MarkdownFactMap>()
        .expect("prepared markdown facts");
    let markdown = super::scope::markdown_files(all_files);
    let mut findings = Vec::new();
    for rule in config.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        let groups = compile_groups(&options)?;
        let files = path_filter::filter_markdown_rule_files(root, config, rule, &markdown)?;
        findings.extend(scan(root, &files, facts, &groups)?);
    }
    sort_findings(&mut findings);
    Ok(findings)
}
