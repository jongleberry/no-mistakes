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
    super::run_catalog_rule(
        root,
        config,
        facts,
        RULE_ID,
        |rule| {
            let mut compiled = compile(&rule.try_rule_options()?)?;
            compiled.report_unknown_indexes = matches!(
                config.effective_rule_analysis(rule)?.unanalyzable,
                crate::config::v2::Unanalyzable::Report | crate::config::v2::Unanalyzable::Error
            );
            Ok((compiled.path.clone(), (compiled, rule.message.clone())))
        },
        |(mut compiled, message), catalog, path| {
            compiled.path = path.to_owned();
            evaluate(&compiled, catalog, message.as_deref())
        },
    )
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
