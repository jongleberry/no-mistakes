use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::{
    collect_prepared_schema_facts, compile_sql_include, PostgresSchemaOptions,
};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::{Context, Result};
use no_mistakes_postgres_rules::table_shape::{
    compile, evaluate_with_deferrals, Compiled, Options,
};
use no_mistakes_postgres_sql::usage::SqlCatalogUsage;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::table_shape::RULE_ID;

super::prepared_rule_entrypoints!(super::check_prepared_sql_rule, compile_applications);

pub(in crate::codebase::rules) fn compile_options(
    options: &Options,
    message: Option<String>,
) -> Result<Compiled> {
    let compiled = compile(options, message)?;
    if compiled.usage_active() {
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
        let options: Options = rule.try_rule_options()?;
        let selectors = options
            .allow_entries()
            .iter()
            .map(|entry| entry.object.clone())
            .collect::<Vec<_>>();
        let audit = super::allow_audit::AllowAudit::new(
            root,
            config,
            rule,
            Some(sources),
            "allow",
            selectors.len(),
        );
        let compiled = compile_options(&options, rule.message.clone())?;
        let allowance = compiled.allow.clone();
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
        let mut located = evaluate_with_deferrals(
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
        located.extend(super::catalog_rule::finish_catalog_allowance(
            &audit,
            allowance.usage(),
            super::catalog_rule::shape_allowance_proven(rule, catalog),
            &selectors,
        ));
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

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
