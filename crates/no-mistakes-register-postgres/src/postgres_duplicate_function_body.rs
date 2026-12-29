use anyhow::Result;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_postgres_rules::duplicate_function_body::{compile, evaluate, Compiled};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::duplicate_function_body::RULE_ID;

super::prepared_rule_entrypoints!(super::check_prepared_schema_rule, compile_applications);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    _files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    super::run_catalog_rule(
        root,
        config,
        facts,
        RULE_ID,
        |rule| {
            let compiled = compile(&rule.try_rule_options()?, rule.message.clone())?
                .with_config_entries(super::config_diagnostic::config_entries(
                    root, config, sources, rule,
                ));
            Ok((compiled.schema_catalog_path().to_owned(), compiled))
        },
        |mut compiled, catalog, path| {
            compiled.set_report_path(path);
            evaluate(catalog, &compiled)
        },
    )
}

fn compile_applications(config: &NoMistakesConfig) -> Result<Vec<Compiled>> {
    config
        .rule_applications(RULE_ID)
        .into_iter()
        .map(|rule| compile(&rule.try_rule_options()?, rule.message.clone()))
        .collect()
}
