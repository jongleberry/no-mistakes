use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use no_mistakes_postgres_rules::key_column_types::{
    compile, evaluate, Compiled, Options, RULE_ID,
};

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &Arc<SourceStore>,
) -> Result<Vec<RuleFinding>> {
    let paths = crate::codebase::postgres::configured_schema_catalog_paths(config, &[RULE_ID])?;
    let facts = crate::codebase::postgres::prepare_embedded_sql_facts(
        root,
        all_files,
        Arc::clone(sources),
        Vec::new(),
        paths,
    );
    check_with_files_sources_and_facts(root, config, all_files, sources, &facts)
}

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    _all_files: &[PathBuf],
    _sources: &SourceStore,
    facts: &CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    for rule in config.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        let compiled = compile(&options, rule.message.clone())?;
        let filter = super::path_filter::RulePathFilter::new(root, config, rule)?;
        if facts.catalog_matches_path(&options.schema_catalog_path, |path| filter.is_match(path)) {
            let catalog = facts.postgres_schema_catalog(&options.schema_catalog_path)?;
            let path = facts.catalog_report_path(&options.schema_catalog_path);
            findings.extend(super::catalog_rule::locate_shape_findings(
                root, config, rule, catalog, path, evaluate(catalog, &compiled, path)?,
            )?);
        }
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
