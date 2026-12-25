use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::suppression::file_disabled;
pub use no_mistakes_rules_quality::markdown_reachability::validate_options;
use no_mistakes_rules_quality::markdown_reachability::Scope;
pub use no_mistakes_rules_quality::markdown_reachability::RULE_ID;
use no_mistakes_rules_quality::markdown_reachability::{compile, evaluate, Options};
use std::path::{Path, PathBuf};

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    facts: &super::markdown_facts::MarkdownFactMap,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Vec<RuleFinding>> {
    let markdown = super::markdown_scope::markdown_files(all_files);
    let mut findings = Vec::new();
    let disabled = |file: &str| file_disabled(root, file, RULE_ID, sources);
    for rule in config.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        let policy = compile(&options)?;
        let target_paths =
            super::path_filter::filter_markdown_rule_files(root, config, rule, &markdown)?;
        let scope_roots = super::markdown_scope::scope_roots(root, config, rule);
        findings.extend(evaluate(
            root,
            &policy,
            Scope {
                targets: &target_paths,
                roots: &scope_roots,
                markdown: &markdown,
                all_files,
                disabled: &disabled,
            },
            facts,
        )?);
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "markdown_reachability/tests.rs"]
mod tests;
