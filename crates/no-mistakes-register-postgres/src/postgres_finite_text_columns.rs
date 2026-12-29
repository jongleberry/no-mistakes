use anyhow::Result;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_postgres_rules::finite_text_columns::{compile, evaluate, Options};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::finite_text_columns::RULE_ID;

super::prepared_rule_entrypoints!(super::check_prepared_schema_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    super::catalog_rule::run_audited_catalog_rule(
        super::PreparedRuleContext::new(root, config, all_files, sources, facts),
        RULE_ID,
        "ignoreTablePatterns",
        |rule, entries| {
            let options: Options = rule.try_rule_options()?;
            let compiled = compile(&options, rule.message.clone())?.with_config_entries(entries);
            Ok((
                options.schema_catalog_path().to_string(),
                compiled,
                options.ignore_table_patterns().to_vec(),
            ))
        },
        |catalog, compiled, path, usage| {
            let evaluation = evaluate(catalog, compiled, path);
            usage.suppress(evaluation.used_ignore_table_patterns.into_iter());
            evaluation.findings
        },
    )
}

#[cfg(test)]
mod tests;
