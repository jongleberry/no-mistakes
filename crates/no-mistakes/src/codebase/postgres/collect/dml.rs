use super::{compile_sql_include, matches_sql_include};
use crate::codebase::postgres::embedded::EmbeddedSqlFileFacts;
use crate::codebase::postgres::statement_facts::SqlLocationDemand;
use crate::codebase::postgres::statement_facts::SqlStatementFileFacts;
use crate::codebase::postgres::statements::{
    extract_sql_statement_facts_with_policy, StatementPolicySources,
};
use crate::codebase::postgres::types::{PostgresFactError, PostgresSchemaOptions};
use crate::codebase::ts_source::SourceStore;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(crate) use no_mistakes_postgres_engine::embedded_dml::{
    embedded_call_facts, embedded_call_facts_with_policy, rebase_embedded_lines,
};

pub(super) fn collect(
    root: &Path,
    sources: &SourceStore,
    files: &[PathBuf],
    schema_options: &PostgresSchemaOptions,
    embedded: &[EmbeddedSqlFileFacts],
    collect_bounds: bool,
    policy: StatementPolicySources<'_>,
) -> Result<Vec<SqlStatementFileFacts>, PostgresFactError> {
    let globs = compile_sql_include(&schema_options.sql_include)?;
    let mut facts = files
        .par_iter()
        .filter(|path| matches_sql_include(root, path, &globs))
        .map(|path| {
            let source = match sources.read_source_path(path) {
                Ok(source) => source,
                Err(error) => {
                    return Err(PostgresFactError::for_path(
                        path,
                        format!("failed to read: {error}"),
                    ))
                }
            };
            let mut file = extract_sql_statement_facts_with_policy(
                &source,
                collect_bounds,
                None,
                SqlLocationDemand::None,
                policy.clone(),
                false,
            );
            file.path = path.clone();
            Ok(file)
        })
        .collect::<Result<Vec<_>, _>>()?;
    for file in embedded {
        facts.extend(
            if policy.collect_grouping
                || policy.collect_json_writes
                || policy.collect_duplicate_keyed_lookups
                || policy.collect_lock_inventory
            {
                embedded_call_facts_with_policy(
                    file,
                    collect_bounds,
                    false,
                    if policy.collect_grouping || policy.collect_duplicate_keyed_lookups {
                        SqlLocationDemand::Full
                    } else {
                        SqlLocationDemand::None
                    },
                    policy.clone(),
                )
            } else {
                embedded_call_facts(file, collect_bounds, false)
            },
        );
    }
    facts.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(facts)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "dml/tests/variant_metadata.rs"]
mod variant_metadata;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod grouping_projection_tests;
