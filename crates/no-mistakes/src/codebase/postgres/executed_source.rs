use super::{extract_embedded_sql_from_program, EmbeddedSqlOptions};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::FileIdMap;
use anyhow::Result;
use rayon::prelude::*;
use std::path::Path;
use std::sync::Arc;

mod imports;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod output;
mod report;

use imports::extract_source_with_imports;
use no_mistakes_postgres_engine::executed_source::{
    imports::resolver,
    output::{append_imported, project_calls},
};
pub use no_mistakes_postgres_engine::executed_source::{
    ExecutedPostgresResolvedImport, ExecutedPostgresSource, ExecutedPostgresSql,
    ExecutedPostgresSqlReport,
};
pub use report::extract_executed_postgres_sql_report;

/// Reuse the embedded-SQL executor analysis for supplied source texts.
/// Ordering follows the supplied files, call sites, then concrete alternatives.
pub fn extract_executed_postgres_sql(
    sources: &[ExecutedPostgresSource],
    options: &EmbeddedSqlOptions,
) -> Result<Vec<ExecutedPostgresSql>> {
    extract_executed_postgres_sql_with_session(sources, options, &AnalysisSession::disabled())
        .map(|report| report.statements)
}

/// Resolve imported SQL values and builder effects only among supplied files.
pub fn extract_executed_postgres_sql_with_imports(
    sources: &[ExecutedPostgresSource],
    options: &EmbeddedSqlOptions,
    imports: &[ExecutedPostgresResolvedImport],
) -> Result<Vec<ExecutedPostgresSql>> {
    extract_executed_postgres_sql_with_imports_and_session(
        sources,
        options,
        imports,
        &AnalysisSession::disabled(),
    )
    .map(|report| report.statements)
}

pub fn extract_executed_postgres_sql_with_session(
    sources: &[ExecutedPostgresSource],
    options: &EmbeddedSqlOptions,
    session: &AnalysisSession,
) -> Result<ExecutedPostgresSqlReport> {
    let batches: Vec<_> = sources
        .par_iter()
        .map(|source| {
            crate::ast::with_owned_request_parse_cache(|| {
                let path = Path::new(&source.file_name);
                session.with_program(path, &Arc::from(source.source.as_str()), |program, text| {
                    let facts = extract_embedded_sql_from_program(path, program, text, options);
                    (
                        project_calls(&source.file_name, facts.calls),
                        facts.undeclared_executor_types,
                    )
                })
            })
        })
        .collect();
    let mut report = ExecutedPostgresSqlReport::default();
    let mut undeclared = Vec::new();
    for batch in batches {
        let (statements, occurrences) = batch?;
        report.statements.extend(statements);
        undeclared.extend(occurrences);
    }
    report.undeclared_executor_types = super::summarize_undeclared_executor_types(&undeclared);
    report.unresolved_executor_receivers =
        super::summarize_unresolved_executor_receivers(&undeclared);
    Ok(report)
}

pub fn extract_executed_postgres_sql_with_imports_and_session(
    sources: &[ExecutedPostgresSource],
    options: &EmbeddedSqlOptions,
    imports: &[ExecutedPostgresResolvedImport],
    session: &AnalysisSession,
) -> Result<ExecutedPostgresSqlReport> {
    let batches: Vec<_> = sources
        .par_iter()
        .map(|source| {
            crate::ast::with_owned_request_parse_cache(|| {
                extract_source_with_imports(source, options, session)
            })
        })
        .collect();
    let mut entries = batches.into_iter().collect::<Result<Vec<_>>>()?;
    let resolve = resolver(&entries, imports)?;
    imports::project_choices(&mut entries, sources, &resolve);
    let mut files = FileIdMap::from_entries(entries);
    let projected_calls = super::query_annotation::project::project_executed(&mut files, resolve);
    let mut report = ExecutedPostgresSqlReport::default();
    let mut undeclared = Vec::new();
    for source in sources {
        let facts = files
            .get(Path::new(&source.file_name))
            .expect("supplied source");
        let embedded = &facts.postgres().embedded_sql[0].1;
        undeclared.extend(embedded.undeclared_executor_types.iter());
        append_imported(
            &mut report.statements,
            source,
            embedded,
            |key| projected_calls.get(key),
            |candidate| {
                (
                    &candidate.text,
                    candidate.complete,
                    candidate.only_value_placeholders,
                )
            },
        );
    }
    report.undeclared_executor_types =
        super::summarize_undeclared_executor_types(undeclared.iter().copied());
    report.unresolved_executor_receivers =
        super::summarize_unresolved_executor_receivers(undeclared);
    Ok(report)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

#[cfg(test)]
mod request_tests;
