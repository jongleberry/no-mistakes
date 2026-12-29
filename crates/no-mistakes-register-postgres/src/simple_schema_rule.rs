use super::RuleFinding;
use anyhow::{Context, Result};
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::postgres::{
    collect_prepared_schema_facts, PostgresSchemaOptions, SqlSchemaFileFacts,
};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_postgres_rules::simple_schema_rule::compile_options;
pub(crate) use no_mistakes_postgres_rules::simple_schema_rule::Options;
use std::path::{Path, PathBuf};

pub(crate) fn run_simple_schema_rule(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    facts: &CheckFactMap,
    rule_id: &str,
    evaluate: impl Fn(&Path, &[&SqlSchemaFileFacts]) -> Vec<RuleFinding>,
) -> Result<Vec<RuleFinding>> {
    super::run_prepared_file_rule(
        super::PreparedRuleContext::new(root, config, all_files, sources, facts),
        rule_id,
        |rule| Ok(compile_options(&rule.try_rule_options()?)),
        |root, opts, files, _, facts| {
            let facts = collect_prepared_schema_facts(root, files, &opts.schema, facts)
                .with_context(|| format!("{rule_id} failed to collect PostgreSQL facts"))?;
            Ok(evaluate(root, &facts))
        },
    )
}

pub(crate) fn collect_schema_facts_with_stale_audit<'a>(
    root: &Path,
    files: &[PathBuf],
    schema: &PostgresSchemaOptions,
    sources: &SourceStore,
    facts: &'a CheckFactMap,
    rule_id: &str,
) -> Result<(Vec<&'a SqlSchemaFileFacts>, bool)> {
    let prepared = collect_prepared_schema_facts(root, files, schema, facts)
        .with_context(|| format!("{rule_id} failed to collect PostgreSQL facts"))?;
    let checked = prepared
        .iter()
        .map(|file| file.ddl_facts())
        .filter(|file| file.unanalyzable_statements.is_empty())
        .map(|file| file.path.clone())
        .collect::<Vec<_>>();
    let scope = super::allow_audit::CheckedScope::new(root, Some(sources), &checked);
    let audit_stale = !schema.sql_include.is_empty()
        && schema.sql_include.iter().all(|pattern| scope.glob(pattern));
    Ok((prepared, audit_stale))
}
