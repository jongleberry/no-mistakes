use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_postgres_rules::column_naming::{
    compile, evaluate_table, finish_evaluation, TableEvaluation,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::column_naming::{validate_options, Options, RULE_ID};

super::prepared_rule_entrypoints!(super::check_prepared_schema_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    super::catalog_rule::run_audited_catalog_rule(
        super::PreparedRuleContext::new(root, config, all_files, sources, facts),
        RULE_ID,
        "ignoreTablePatterns",
        |rule| {
            let options: Options = rule.try_rule_options()?;
            let compiled = compile(&options, rule.message.clone())?;
            Ok((
                options.schema_catalog_path.clone(),
                compiled,
                options.ignore_table_patterns.clone(),
            ))
        },
        |catalog, compiled, path, usage| {
            let tables = catalog.logical_tables().collect::<Vec<_>>();
            let table_evaluation = tables
                .into_par_iter()
                .map(|table| evaluate_table(catalog, compiled, path, table))
                .reduce(
                    TableEvaluation::empty,
                    TableEvaluation::merge,
                );
            let evaluation = finish_evaluation(catalog, compiled, path, table_evaluation);
            usage.suppress(evaluation.used_ignore_patterns.into_iter());
            evaluation.findings
        },
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
