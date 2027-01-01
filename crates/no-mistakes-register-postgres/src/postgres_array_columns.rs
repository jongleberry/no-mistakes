use crate::CheckFactMapPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_postgres_rules::array_columns::{compile, evaluate_with_deferred, Options};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::array_columns::RULE_ID;

super::prepared_rule_entrypoints!(super::check_prepared_schema_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    _all_files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    super::run_catalog_rule(
        root,
        config,
        facts,
        RULE_ID,
        |rule| {
            let options: Options = rule.try_rule_options()?;
            let compiled = compile(&options, rule.message.clone())?.with_config_entries(
                super::config_diagnostic::config_entries(root, config, sources, rule),
            );
            Ok((options.schema_catalog_path, compiled))
        },
        |compiled, catalog, path| {
            let mut deferred = Default::default();
            let findings = evaluate_with_deferred(catalog, &compiled, path, &mut deferred);
            facts.report_deferred_type(RULE_ID, catalog, deferred);
            findings
        },
    )
}

#[cfg(test)]
mod tests;
