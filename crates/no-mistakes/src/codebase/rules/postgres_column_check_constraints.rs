use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::column_check_constraints::{
    compile, evaluate, Compiled, Options, PostgresColumnCheckAllowEntry,
    PostgresColumnCheckConstraintsOptions, PostgresColumnCheckPredicate,
    PostgresColumnCheckRequirement, RULE_ID,
};

super::prepared_rule_entrypoints!(super::check_prepared_schema_rule, compile_applications);

fn compile_applications(config: &NoMistakesConfig) -> Result<()> {
    for rule in config.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        compile(&options, rule.message.clone())?;
    }
    Ok(())
}

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    _files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    super::run_rule_applications(config, RULE_ID, |rule| {
        let options: Options = rule.try_rule_options()?;
        let compiled = compile(&options, rule.message.clone())?
            .with_config_entries(super::config_diagnostic::config_entries(root, config, sources, rule));
        if options.schema_catalog_path.is_empty() {
            return Ok(Vec::new());
        }
        let Some(catalog) = super::selected_schema_catalog(
            root,
            config,
            rule,
            facts,
            &options.schema_catalog_path,
        )?
        else {
            return Ok(Vec::new());
        };
        let path = facts.catalog_report_path(&options.schema_catalog_path);
        super::catalog_rule::locate_shape_findings(
            root, config, rule, catalog, path, evaluate(&compiled, catalog, path),
        )
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
