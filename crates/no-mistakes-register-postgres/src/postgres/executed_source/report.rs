//! Additive diagnostics over the same extraction, without treating omissions as SQL.
use super::{
    EmbeddedSqlOptions, ExecutedPostgresResolvedImport, ExecutedPostgresSource,
    ExecutedPostgresSqlReport,
};
use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;

/// Preserve extraction's statements while exposing diagnostic counts. `Some`
/// selects supplied-import resolution, including when the edge list is empty.
pub fn extract_executed_postgres_sql_report(
    sources: &[ExecutedPostgresSource],
    options: &EmbeddedSqlOptions,
    imports: Option<&[ExecutedPostgresResolvedImport]>,
) -> Result<ExecutedPostgresSqlReport> {
    let session = AnalysisSession::disabled();
    match imports {
        Some(imports) => super::extract_executed_postgres_sql_with_imports_and_session(
            sources, options, imports, &session,
        ),
        None => super::extract_executed_postgres_sql_with_session(sources, options, &session),
    }
}
