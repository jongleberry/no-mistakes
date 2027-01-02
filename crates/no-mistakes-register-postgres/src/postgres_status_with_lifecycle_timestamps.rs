use crate::CheckFactMapPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::status_with_lifecycle_timestamps::{
    compile_options, evaluate, Compiled, Options, RULE_ID,
};

super::prepared_rule_entrypoints!(super::check_prepared_schema_rule, compile_applications);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    _files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    for rule in config.rule_applications(RULE_ID) {
        let mut compiled = compile_options(&rule.try_rule_options()?, rule.message.clone())?
            .with_config_entries(super::config_diagnostic::config_entries(
                root, config, sources, rule,
            ));
        let filter = super::path_filter::RulePathFilter::new(root, config, rule)?;
        if !facts.catalog_matches_path(&compiled.schema_catalog_path, |path| filter.is_match(path))
        {
            continue;
        }
        let catalog = facts.postgres_schema_catalog(&compiled.schema_catalog_path)?;
        compiled.schema_catalog_path = facts
            .catalog_report_path(&compiled.schema_catalog_path)
            .into();
        findings.extend(super::catalog_rule::locate_shape_findings(
            root,
            config,
            rule,
            catalog,
            &compiled.schema_catalog_path,
            evaluate(&compiled, catalog),
        )?);
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}

fn compile_applications(config: &NoMistakesConfig) -> Result<Vec<Compiled>> {
    config
        .rule_applications(RULE_ID)
        .into_iter()
        .map(|rule| compile_options(&rule.try_rule_options()?, rule.message.clone()))
        .collect()
}

#[cfg(test)]
mod tests;
