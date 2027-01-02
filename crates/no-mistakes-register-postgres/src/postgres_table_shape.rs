use crate::postgres::{collect_prepared_schema_facts, compile_sql_include, PostgresSchemaOptions};
use crate::CheckFactMapPostgresExt as _;
use anyhow::{Context, Result};
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_postgres_rules::table_shape::{
    compile, evaluate_with_deferrals, Compiled, Options,
};
use no_mistakes_postgres_sql::usage::SqlCatalogUsage;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::table_shape::RULE_ID;

pub(crate) fn source_mode(rule: &no_mistakes_core::config::v2::schema::RuleDef) -> bool {
    rule.rule == RULE_ID
        && rule.options.get("mode").and_then(|value| value.as_str()) == Some("source")
}

super::prepared_rule_entrypoints!(super::check_prepared_sql_rule, compile_applications);

pub(crate) fn compile_options(options: &Options, message: Option<String>) -> Result<Compiled> {
    let compiled = compile(options, message)?;
    if compiled.usage_active() || compiled.source_mode {
        compile_sql_include(compiled.sql_include())
            .context("postgres-table-shape option sqlInclude")?;
    }
    Ok(compiled)
}

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: &CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    for rule in config.rule_applications(RULE_ID) {
        let compiled = compile_options(&rule.try_rule_options()?, rule.message.clone())?
            .with_config_entries(super::config_diagnostic::config_entries(
                root, config, sources, rule,
            ));
        if compiled.source_mode {
            let selected = super::selected_rule_files(root, config, rule, files)?;
            let options = PostgresSchemaOptions {
                sql_include: compiled.sql_include().to_vec(),
            };
            let paths = super::postgres::postgres_sql_paths(root, &selected, &options)?;
            anyhow::ensure!(
                !paths.is_empty(),
                "{RULE_ID} option sqlInclude: no source SQL files matched"
            );
            for path in paths {
                if let Some(file) = facts.postgres_readable_schema(&path)? {
                    let rel =
                        no_mistakes_core::codebase::ts_source::relative_slash_path(root, &path);
                    findings.extend(no_mistakes_postgres_rules::table_shape::evaluate_source(
                        &compiled, &rel, file,
                    ));
                }
            }
            continue;
        }
        let filter = super::path_filter::RulePathFilter::new(root, config, rule)?;
        if !facts.catalog_matches_path(compiled.schema_catalog_path(), |path| filter.is_match(path))
        {
            continue;
        }
        let catalog = facts.postgres_schema_catalog(compiled.schema_catalog_path())?;
        let report_path = facts
            .catalog_report_path(compiled.schema_catalog_path())
            .to_owned();
        let usage = if compiled.usage_active() {
            Some(collect_usage(root, files, compiled.sql_include(), facts)?)
        } else {
            None
        };
        let located = evaluate_with_deferrals(
            compiled.with_report_path(report_path.clone()),
            catalog,
            usage.as_ref(),
            |file| {
                if !filter.is_match(Path::new(file)) {
                    return;
                }
                if let Some(evidence) = &facts.baseline_sql_gaps {
                    evidence.deferred_shapes.insert(file.to_owned());
                }
            },
        )?;
        findings.extend(super::catalog_rule::locate_shape_findings(
            root,
            config,
            rule,
            catalog,
            &report_path,
            located,
        )?);
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}

fn collect_usage(
    root: &Path,
    files: &[PathBuf],
    sql_include: &[String],
    facts: &CheckFactMap,
) -> Result<SqlCatalogUsage> {
    let options = PostgresSchemaOptions {
        sql_include: sql_include.to_vec(),
    };
    let selected = collect_prepared_schema_facts(root, files, &options, facts)?;
    no_mistakes_postgres_rules::table_shape::merge_usage(selected)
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
