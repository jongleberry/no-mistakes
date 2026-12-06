use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::materialized_view_shape::{
    compile, evaluate, usable, BaseTable, Compiled, Options, RULE_ID,
};

super::prepared_rule_entrypoints!(super::check_prepared_schema_rule, compile_applications);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    _files: &[PathBuf],
    _sources: &crate::codebase::ts_source::SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    super::run_rule_applications(config, RULE_ID, |rule| {
        let mut compiled = compile(&rule.try_rule_options()?)?;
        let Some(catalog) =
            super::selected_schema_catalog(root, config, rule, facts, &compiled.path)?
        else {
            return Ok(Vec::new());
        };
        compiled.path = facts.catalog_report_path(&compiled.path).into();
        Ok(evaluate(&compiled, catalog, rule.message.as_deref()))
    })
}

fn compile_applications(config: &NoMistakesConfig) -> Result<Vec<Compiled>> {
    config
        .rule_applications(RULE_ID)
        .into_iter()
        .map(|rule| compile(&rule.try_rule_options()?))
        .collect()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
