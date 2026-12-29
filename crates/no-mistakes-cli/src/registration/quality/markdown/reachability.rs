use anyhow::Result;
use no_mistakes_core::codebase::rules::{path_filter, sort_findings};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::suppression::file_disabled;
use no_mistakes_rules_quality::markdown_facts::MarkdownFactMap;
use no_mistakes_rules_quality::markdown_reachability::{
    compile, evaluate, Options, Scope, RULE_ID,
};
use std::any::Any;
use std::path::{Path, PathBuf};

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    facts: &(dyn Any + Send + Sync),
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    let facts = facts
        .downcast_ref::<MarkdownFactMap>()
        .expect("prepared markdown facts");
    let markdown = super::scope::markdown_files(all_files);
    let mut findings = Vec::new();
    let disabled = |file: &str| file_disabled(root, file, RULE_ID, sources);
    for rule in config.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        let policy = compile(&options)?;
        let target_paths = path_filter::filter_markdown_rule_files(root, config, rule, &markdown)?;
        let scope_roots = super::scope::scope_roots(root, config, rule);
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
    sort_findings(&mut findings);
    Ok(findings)
}
