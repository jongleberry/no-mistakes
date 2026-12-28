//! Native SQL projections from one prepared parse per selected source.
use super::{
    write_sql_paths, Arc, CheckFactPlan, Path, PathBuf, PreparationError, PreparedPostgresFacts,
    SourceStore,
};
use no_mistakes_postgres_engine::prepared::sql::{project, SqlDemand};
use rayon::prelude::*;

mod output;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
pub(super) use no_mistakes_postgres_engine::prepared::sql::statement_sources;

pub(super) fn collect(
    root: &Path,
    files: &[PathBuf],
    sources: &SourceStore,
    plan: &CheckFactPlan,
    out: &mut PreparedPostgresFacts,
) {
    // Invalid globs are diagnosed when each rule validates/selects its paths.
    let schema_paths = crate::codebase::postgres::postgres_sql_paths(
        root,
        files,
        &crate::codebase::postgres::PostgresSchemaOptions {
            sql_include: plan.postgres_sql_include.clone(),
        },
    )
    .unwrap_or_default();
    let schema_set = crate::codebase::check_facts::PathMembership::new(&schema_paths);
    let mut paths = schema_paths.clone();
    let write_paths = write_sql_paths(root, files, plan);
    let dml_write_set = (plan.postgres_dml
        && !plan.postgres_explain_write_rollback_paths.is_empty())
    .then(|| crate::codebase::check_facts::PathMembership::new(&write_paths));
    paths.extend(write_paths.iter().cloned());
    paths.extend(plan.postgres_explain_write_rollback_paths.iter().cloned());
    paths.sort();
    paths.dedup();
    let demand = SqlDemand {
        postgres_body_bounds: plan.postgres_body_bounds,
        postgres_bounds: plan.postgres_bounds,
        postgres_catalog_usage: plan.postgres_catalog_usage,
        postgres_duplicate_keyed_lookups: plan.postgres_duplicate_keyed_lookups,
        postgres_grouping: plan.postgres_grouping,
        postgres_resolved_queries: plan.postgres_resolved_queries,
        postgres_index_probes: plan.postgres_index_probes,
        postgres_json_writes: plan.postgres_json_writes,
        postgres_lock_inventory: plan.postgres_lock_inventory,
        postgres_query_complexity: plan.postgres_query_complexity,
        postgres_sql_failure_lines: plan.postgres_sql_failure_lines,
        postgres_view_uses: plan.postgres_view_uses,
    };
    let rows: Vec<_> = paths
        .par_iter()
        .map(|path| {
            let source = sources.read_source_path(path).map_err(|error| {
                Arc::new(PreparationError {
                    message: Arc::from(format!("failed to collect PostgreSQL facts: {error}")),
                    source_kind: Some(error.kind()),
                })
            });
            let schema_selected = plan.postgres_schema && schema_set.contains(path);
            let dml_selected = plan.postgres_dml
                && dml_write_set
                    .as_ref()
                    .is_none_or(|writes| schema_set.contains(path) || writes.contains(path));
            let explain_selected = plan.postgres_explain_write_rollback_paths.contains(path);
            project(
                path,
                source,
                &demand,
                schema_selected,
                dml_selected,
                explain_selected,
                |parsed| {
                    plan.baseline_ratchet
                        .then(|| super::super::ratchet::native::ratchet_scope(plan, root, path))
                        .flatten()
                        .map(|(ddl_only, check_copied_columns)| {
                            let mut file = parsed
                                .map(|(source, tokens, has_failures)| {
                                    super::super::ratchet::native::prepare(
                                        source,
                                        tokens,
                                        has_failures,
                                    )
                                })
                                .unwrap_or_default();
                            file.ddl_only = ddl_only;
                            file.check_copied_columns = check_copied_columns;
                            file
                        })
                },
            )
        })
        .collect();
    output::insert(out, rows);
}
