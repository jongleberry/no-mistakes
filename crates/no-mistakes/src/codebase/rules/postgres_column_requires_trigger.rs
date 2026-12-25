use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::column_requires_trigger::{
    compile_options, evaluate, Compiled, Options, RequirementOptions, RULE_ID,
};

super::prepared_rule_entrypoints!(super::check_prepared_schema_rule, compile_applications);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    _files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    super::run_catalog_rule(
        root,
        config,
        facts,
        RULE_ID,
        |rule| {
            let compiled = compile_options(&rule.try_rule_options()?)?.with_config_entries(
                super::config_diagnostic::config_entries(root, config, sources, rule),
            );
            Ok((compiled.schema_catalog_path.clone(), compiled))
        },
        |mut compiled, catalog, path| {
            compiled.schema_catalog_path = path.to_owned();
            evaluate(&compiled, catalog)
        },
    )
}

fn compile_applications(config: &NoMistakesConfig) -> Result<Vec<Compiled>> {
    config
        .rule_applications(RULE_ID)
        .into_iter()
        .map(|rule| compile_options(&rule.try_rule_options()?))
        .collect()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
