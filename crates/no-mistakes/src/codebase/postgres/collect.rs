use super::embedded::{EmbeddedSqlFileFacts, EmbeddedSqlOptions};
use super::types::{PostgresFactError, PostgresFacts, PostgresSchemaOptions, SqlSchemaFileFacts};
use crate::codebase::check_facts::CheckFactPlan;
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::ts_source::SourceStore;
pub use no_mistakes_postgres_engine::collect::{
    compile_sql_include, matches_sql_include, postgres_sql_paths,
};
pub(crate) use no_mistakes_postgres_engine::collect::{dml, matches_sql_include_relative};
use std::path::{Path, PathBuf};

/// Read `sql_paths` through `sources` and extract migration schema facts.
pub fn extract_schema_facts(
    root: &Path,
    sources: &SourceStore,
    sql_paths: &[PathBuf],
) -> Result<Vec<SqlSchemaFileFacts>, PostgresFactError> {
    no_mistakes_postgres_engine::collect::extract_schema_facts(root, sources, sql_paths)
}

/// Filter candidates with `sql_include` globs, then extract schema facts.
pub fn collect_schema_facts(
    root: &Path,
    sources: &SourceStore,
    candidate_paths: &[PathBuf],
    options: &PostgresSchemaOptions,
) -> Result<Vec<SqlSchemaFileFacts>, PostgresFactError> {
    no_mistakes_postgres_engine::collect::collect_schema_facts(
        root,
        sources,
        candidate_paths,
        options,
    )
}

/// Read TS/JS paths through `sources` and extract executor call SQL.
pub fn extract_embedded_sql_facts(
    root: &Path,
    sources: &SourceStore,
    ts_paths: &[PathBuf],
    options: &EmbeddedSqlOptions,
) -> Result<Vec<EmbeddedSqlFileFacts>, PostgresFactError> {
    no_mistakes_postgres_engine::collect::extract_embedded_sql_facts(
        root, sources, ts_paths, options,
    )
}

/// Project selected schema files from the request-owned fact pass.
#[doc(hidden)]
pub fn collect_prepared_schema_facts<'a>(
    root: &Path,
    candidates: &[PathBuf],
    options: &PostgresSchemaOptions,
    facts: &'a crate::codebase::check_facts::CheckFactMap,
) -> anyhow::Result<Vec<&'a SqlSchemaFileFacts>> {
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
            crate::codebase::postgres::statements::StatementPolicySources {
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

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod lossy_sql_tests;
