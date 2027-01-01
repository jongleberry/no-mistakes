use crate::CheckFactMapPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::key_column_types::{
    compile, evaluate, Compiled, Options, RULE_ID,
};

super::prepared_rule_entrypoints!(super::check_prepared_schema_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    _all_files: &[PathBuf],
    sources: &SourceStore,
    facts: &CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    for rule in config.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        let compiled = compile(&options, rule.message.clone())?.with_config_entries(
            super::config_diagnostic::config_entries(root, config, sources, rule),
        );
        let filter = super::path_filter::RulePathFilter::new(root, config, rule)?;
        if facts.catalog_matches_path(&options.schema_catalog_path, |path| filter.is_match(path)) {
            let catalog = facts.postgres_schema_catalog(&options.schema_catalog_path)?;
            let path = facts.catalog_report_path(&options.schema_catalog_path);
            let mut deferred = Default::default();
            let evaluated = no_mistakes_postgres_rules::key_column_types::evaluate_with_deferred(
                catalog,
                &compiled,
                path,
                &mut deferred,
            )?;
            facts.report_deferred_type(RULE_ID, catalog, deferred);
            findings.extend(super::catalog_rule::locate_shape_findings(
                root, config, rule, catalog, path, evaluated,
            )?);
        }
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}

#[cfg(test)]
mod tests;
