use anyhow::Result;
#[cfg(feature = "mermaid-validation")]
use merman_analysis::Analyzer;
#[cfg(not(feature = "mermaid-validation"))]
use no_mistakes_core::codebase::rules::path_filter;
#[cfg(feature = "mermaid-validation")]
use no_mistakes_core::codebase::rules::{path_filter, sort_findings, source_store_for_files};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
#[cfg(feature = "mermaid-validation")]
use no_mistakes_rules_quality::markdown_facts::{MarkdownFactMap, MarkdownFactPlan};
#[cfg(not(feature = "mermaid-validation"))]
use no_mistakes_rules_quality::markdown_mermaid_validation::feature_disabled_message;
#[cfg(feature = "mermaid-validation")]
use no_mistakes_rules_quality::markdown_mermaid_validation::scan;
pub(crate) use no_mistakes_rules_quality::markdown_mermaid_validation::RULE_ID;
use std::any::Any;
use std::path::{Path, PathBuf};

#[cfg(feature = "mermaid-validation")]
pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = source_store_for_files(files);
    let mut plan = MarkdownFactPlan::default();
    plan.request_pulldown(fact_candidate_files(root, config, files)?);
    let facts = MarkdownFactMap::prepare(&plan, &sources);
    check_with_files_and_facts(root, config, files, &facts)
}

pub(crate) fn fact_candidate_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    let documents = super::scope::mermaid_document_files(files);
    let mut targets = Vec::new();
    for rule in config.rule_applications(RULE_ID) {
        targets.extend(path_filter::filter_markdown_rule_files(
            root, config, rule, &documents,
        )?);
    }
    targets.sort();
    targets.dedup();
    Ok(targets)
}

#[cfg(not(feature = "mermaid-validation"))]
pub(crate) fn check_with_files(
    _root: &Path,
    _config: &NoMistakesConfig,
    _files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    anyhow::bail!(feature_disabled_message())
}

#[cfg(feature = "mermaid-validation")]
pub(crate) fn check_with_files_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: &(dyn Any + Send + Sync),
) -> Result<Vec<RuleFinding>> {
    let facts = facts
        .downcast_ref::<MarkdownFactMap>()
        .expect("prepared markdown facts");
    let documents = super::scope::mermaid_document_files(files);
    let analyzer = Analyzer::new();
    let all = config
        .rule_applications(RULE_ID)
        .into_iter()
        .map(|rule| -> Result<Vec<RuleFinding>> {
            let targets = path_filter::filter_markdown_rule_files(root, config, rule, &documents)?;
            scan(root, &targets, facts, &analyzer)
        })
        .collect::<Result<Vec<_>>>()?;
    let mut findings = all.into_iter().flatten().collect();
    sort_findings(&mut findings);
    Ok(findings)
}

#[cfg(not(feature = "mermaid-validation"))]
pub(crate) fn check_with_files_and_facts(
    _root: &Path,
    _config: &NoMistakesConfig,
    _files: &[PathBuf],
    _facts: &(dyn Any + Send + Sync),
) -> Result<Vec<RuleFinding>> {
    anyhow::bail!(feature_disabled_message())
}
