use super::{compile_sql_include, matches_sql_include};
use crate::embedded::EmbeddedSqlFileFacts;
use crate::statements::{extract_sql_statement_facts_with_policy, StatementPolicySources};
use crate::types::{PostgresFactError, PostgresSchemaOptions};
use no_mistakes_postgres_sql::statement_facts::SqlLocationDemand;
use no_mistakes_postgres_sql::statement_facts::SqlStatementFileFacts;
use no_mistakes_ts_analysis::source_access::SourceAccess;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub use crate::embedded_dml::{
    embedded_call_facts, embedded_call_facts_with_policy, rebase_embedded_lines,
};

pub fn collect(
    root: &Path,
    sources: &dyn SourceAccess,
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
            if policy.collect_resolved_queries
                || policy.collect_grouping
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

#[cfg(test)]
mod grouping_projection_tests;
