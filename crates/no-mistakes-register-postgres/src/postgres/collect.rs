use no_mistakes_core::codebase::check_facts::CheckFactPlan;
use no_mistakes_core::codebase::dependencies::extract::is_indexable;
use no_mistakes_core::codebase::postgres::{
    collect_schema_facts, extract_embedded_sql_facts, postgres_sql_paths, EmbeddedSqlOptions,
    PostgresFactError, PostgresFacts, PostgresSchemaOptions, SqlSchemaFileFacts,
};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_postgres_engine::collect::dml;
use std::path::{Path, PathBuf};

/// Project selected schema files from the request-owned fact pass.
pub fn collect_prepared_schema_facts<'a>(
    root: &Path,
    candidates: &[PathBuf],
    options: &PostgresSchemaOptions,
    facts: &'a no_mistakes_core::codebase::check_facts::CheckFactMap,
) -> anyhow::Result<Vec<&'a SqlSchemaFileFacts>> {
    use crate::CheckFactMapPostgresExt as _;
    let mut schema = postgres_sql_paths(root, candidates, options)?
        .iter()
        .map(|path| facts.postgres_schema_file(path))
        .collect::<anyhow::Result<Vec<_>>>()?;
    schema.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(schema)
}

/// Collect only the fact sets requested by `plan`. Later rules call this.
pub fn collect_postgres_facts(
    root: &Path,
    sources: &SourceStore,
    files: &[PathBuf],
    plan: &CheckFactPlan,
    schema_options: &PostgresSchemaOptions,
    embedded_options: &EmbeddedSqlOptions,
) -> Result<PostgresFacts, PostgresFactError> {
    let schema = if plan.postgres_schema {
        collect_schema_facts(root, sources, files, schema_options)?
    } else {
        Vec::new()
    };
    let embedded = if plan.embedded_sql || plan.postgres_dml {
        let ts_paths: Vec<PathBuf> = files
            .iter()
            .filter(|path| is_indexable(path))
            .cloned()
            .collect();
        extract_embedded_sql_facts(root, sources, &ts_paths, embedded_options)?
    } else {
        Vec::new()
    };
    let statements = if plan.postgres_dml {
        dml::collect(
            root,
            sources,
            files,
            schema_options,
            &embedded,
            plan.postgres_bounds,
            no_mistakes_core::codebase::postgres::statements::StatementPolicySources {
                collect_lock_inventory: plan.postgres_lock_inventory,
                collect_json_writes: plan.postgres_json_writes,
                collect_duplicate_keyed_lookups: plan.postgres_duplicate_keyed_lookups,
                collect_lookup_steps: embedded_options.track_lookup_key_bindings,
                collect_view_uses: plan.postgres_view_uses,
                collect_resolved_queries: plan.postgres_resolved_queries,
                collect_grouping: plan.postgres_grouping,
                ..Default::default()
            },
        )?
    } else {
        Vec::new()
    };
    Ok(PostgresFacts {
        schema,
        embedded,
        statements,
    })
}

#[cfg(test)]
mod fixture_errors_tests;
#[cfg(test)]
mod lossy_sql_tests;
#[cfg(test)]
mod tests;
