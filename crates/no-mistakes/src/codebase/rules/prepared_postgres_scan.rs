use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::{
    EmbeddedSqlFileFacts, EmbeddedSqlOptions, PostgresSchemaOptions, SchemaCatalog,
    SqlStatementFileFacts,
};
use std::path::{Path, PathBuf};

pub(crate) struct PreparedSqlInputs<'a> {
    pub(crate) catalog: &'a SchemaCatalog,
    pub(crate) native_statement_count: usize,
    pub(crate) statements: Vec<&'a SqlStatementFileFacts>,
    pub(crate) embedded: Vec<&'a EmbeddedSqlFileFacts>,
}

pub(crate) fn collect_prepared_sql_inputs<'a>(
    root: &Path,
    files: &[PathBuf],
    schema: &PostgresSchemaOptions,
    catalog_path: &str,
    embedded_options: &EmbeddedSqlOptions,
    prepared: Option<&'a dyn SqlFactContext>,
) -> anyhow::Result<PreparedSqlInputs<'a>> {
    let prepared =
        prepared.ok_or_else(|| anyhow::anyhow!("prepared PostgreSQL facts are required"))?;
    let catalog = prepared.prepared().postgres_schema_catalog(catalog_path)?;
    let paths = crate::codebase::postgres::postgres_sql_paths(root, files, schema)?;
    let PreparedStatements {
        native_statement_count,
        statements,
        embedded,
    } = prepared_statements(files, &paths, embedded_options, prepared)?;
    Ok(PreparedSqlInputs {
        catalog,
        native_statement_count,
        statements,
        embedded,
    })
}

pub(crate) struct PreparedStatements<'a> {
    pub(crate) native_statement_count: usize,
    pub(crate) statements: Vec<&'a SqlStatementFileFacts>,
    pub(crate) embedded: Vec<&'a EmbeddedSqlFileFacts>,
}

/// The statements of the selected SQL files, then those embedded in application files.
pub(crate) fn prepared_statements<'a>(
    files: &[PathBuf],
    sql_paths: &[PathBuf],
    embedded_options: &EmbeddedSqlOptions,
    prepared: &'a dyn SqlFactContext,
) -> anyhow::Result<PreparedStatements<'a>> {
    let mut statements = Vec::new();
    let mut embedded = Vec::new();
    for path in sql_paths {
        statements.extend(prepared.postgres_statements(path, None)?.iter());
    }
    let native_statement_count = statements.len();
    for path in files.iter().filter(|path| {
        crate::codebase::dependencies::extract::is_indexable(path)
            || (!prepared.is_low_sql()
                && crate::codebase::postgres::supports_non_ts_sql(path, embedded_options))
    }) {
        embedded.push(prepared.embedded_sql(path, embedded_options)?);
        statements.extend(
            prepared
                .postgres_statements(path, Some(embedded_options))?
                .iter(),
        );
    }
    Ok(PreparedStatements {
        native_statement_count,
        statements,
        embedded,
    })
}

/// The application files a rule reads when it supports TypeScript and Rust SQLx only.
pub(crate) fn ts_and_rust_sql_files(
    files: Vec<PathBuf>,
    embedded_options: &EmbeddedSqlOptions,
    prepared: &dyn SqlFactContext,
) -> Vec<PathBuf> {
    let rust = |path: &Path| {
        !prepared.is_low_sql()
            && crate::codebase::postgres::prepared::rust_sql::supports(path, embedded_options)
    };
    files
        .into_iter()
        .filter(|path| crate::codebase::dependencies::extract::is_indexable(path) || rust(path))
        .collect()
}

/// Allow audits need the original selection, but skipped JS/TS files are
/// neither query sites nor direct source demands. Imported dependencies are
/// added separately, so a skipped helper can still block a dependent query.
pub(super) fn readable_sites(
    files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
) -> Option<Vec<PathBuf>> {
    let skipped = |path: &PathBuf| {
        crate::codebase::dependencies::extract::is_indexable(path) && sources.skipped_source(path)
    };
    files.iter().any(skipped).then(|| {
        files
            .iter()
            .filter(|path| !skipped(path))
            .cloned()
            .collect()
    })
}
