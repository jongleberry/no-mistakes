use super::embedded::{extract_embedded_sql_from_source, EmbeddedSqlFileFacts, EmbeddedSqlOptions};
use super::types::{PostgresFactError, PostgresSchemaOptions, SqlSchemaFileFacts};
use no_mistakes_postgres_sql::migration::extract_migration_facts;

use globset::{Glob, GlobSet, GlobSetBuilder};
use no_mistakes_rule_kernel::paths::{normalize_glob, relative_slash_path};
use no_mistakes_ts_analysis::source_access::SourceAccess;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub mod dml;

/// Read `sql_paths` through `sources` and extract migration schema facts.
pub fn extract_schema_facts(
    _root: &Path,
    sources: &dyn SourceAccess,
    sql_paths: &[PathBuf],
) -> Result<Vec<SqlSchemaFileFacts>, PostgresFactError> {
    let mut facts = sql_paths
        .par_iter()
        .map(|path| schema_file_facts(path, sources))
        .collect::<Result<Vec<_>, _>>()?;
    facts.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(facts)
}

/// Filter candidates with `sql_include` globs, then extract schema facts.
pub fn collect_schema_facts(
    root: &Path,
    sources: &dyn SourceAccess,
    candidate_paths: &[PathBuf],
    options: &PostgresSchemaOptions,
) -> Result<Vec<SqlSchemaFileFacts>, PostgresFactError> {
    let sql_paths = postgres_sql_paths(root, candidate_paths, options)?;
    extract_schema_facts(root, sources, &sql_paths)
}

/// Select static PostgreSQL files using the same `sqlInclude` semantics as
/// schema fact collection. Query rules use this when an opt-in needs to scan
/// checked-in `.sql` query files rather than only typed executor calls.
pub fn postgres_sql_paths(
    root: &Path,
    candidate_paths: &[PathBuf],
    options: &PostgresSchemaOptions,
) -> Result<Vec<PathBuf>, PostgresFactError> {
    let globs = compile_sql_include(&options.sql_include)?;
    Ok(candidate_paths
        .iter()
        .filter(|path| matches_sql_include(root, path, &globs))
        .cloned()
        .collect())
}

/// Read TS/JS paths through `sources` and extract executor call SQL.
pub fn extract_embedded_sql_facts(
    _root: &Path,
    sources: &dyn SourceAccess,
    ts_paths: &[PathBuf],
    options: &EmbeddedSqlOptions,
) -> Result<Vec<EmbeddedSqlFileFacts>, PostgresFactError> {
    let mut facts = ts_paths
        .par_iter()
        .map(|path| embedded_file_facts(path, sources, options))
        .collect::<Result<Vec<_>, _>>()?;
    facts.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(facts)
}

fn schema_file_facts(
    path: &Path,
    sources: &dyn SourceAccess,
) -> Result<SqlSchemaFileFacts, PostgresFactError> {
    let source = read_source(path, sources)?;
    let mut facts = extract_migration_facts(&source);
    facts.set_path(path.to_path_buf());
    Ok(facts)
}

fn embedded_file_facts(
    path: &Path,
    sources: &dyn SourceAccess,
    options: &EmbeddedSqlOptions,
) -> Result<EmbeddedSqlFileFacts, PostgresFactError> {
    let source = read_source(path, sources)?;
    Ok(extract_embedded_sql_from_source(path, &source, options))
}

fn read_source(
    path: &Path,
    sources: &dyn SourceAccess,
) -> Result<std::sync::Arc<str>, PostgresFactError> {
    sources
        .read_source_path(path)
        .map_err(|error| PostgresFactError::for_path(path, format!("failed to read: {error}")))
}

pub fn compile_sql_include(patterns: &[String]) -> Result<GlobSet, PostgresFactError> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        let glob = Glob::new(&normalize_glob(pattern)).map_err(|error| {
            PostgresFactError::message(format!("invalid sqlInclude glob {pattern:?}: {error}"))
        })?;
        builder.add(glob);
    }
    builder
        .build()
        .map_err(|error| PostgresFactError::message(format!("invalid sqlInclude globs: {error}")))
}

pub fn matches_sql_include(root: &Path, path: &Path, globs: &GlobSet) -> bool {
    matches_sql_include_relative(path, &relative_slash_path(root, path), globs)
}

pub fn matches_sql_include_relative(path: &Path, relative: &str, globs: &GlobSet) -> bool {
    globs.is_match(relative)
        || path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| globs.is_match(name))
}

#[cfg(test)]
mod tests;
