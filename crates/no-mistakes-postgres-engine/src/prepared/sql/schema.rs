use super::{statement_sources, Arc, Parsed, Path, SqlDemand, SqlSchemaFileFacts};
use sqlparser::tokenizer::Location;

pub(super) fn project(
    path: &Path,
    source: &str,
    parsed: &Parsed<'_>,
    locs: Option<&[Location]>,
    plan: &SqlDemand,
) -> Arc<SqlSchemaFileFacts> {
    let Parsed {
        statements,
        functions,
        failures,
        prepared,
        statement_sources,
        ..
    } = parsed;
    let mut functions = functions.clone();
    functions.extend_from_slice(&prepared.functions());
    let tokens = statement_sources::for_schema(prepared.tokens(), statement_sources, locs);
    let rollback =
        no_mistakes_postgres_sql::rollback_sections::rollback_sections(prepared.tokens());
    let forward = |line| !rollback.iter().any(|range| range.contains(&line));
    // Keep each statement paired with its original tokens and coordinates, including
    // after parser recovery. DML and script checks still see the full prepared parse.
    let positions = locs.unwrap_or_default();
    let mut kept = Vec::new();
    let mut starts = Vec::new();
    let mut slices = Vec::new();
    let mut errors = Vec::new();
    let (schema, sources, locations, gaps) = if rollback.is_empty() {
        (
            statements.as_slice(),
            tokens.as_slice(),
            locs,
            failures.as_slice(),
        )
    } else {
        for ((statement, start), slice) in statements.iter().zip(positions).zip(&tokens) {
            if forward(start.line as usize) {
                kept.push(statement.clone());
                starts.push(*start);
                slices.push(*slice);
            }
        }
        errors.extend(failures.iter().filter(|error| forward(error.line)).cloned());
        functions.retain(|call| forward(call.line));
        (
            kept.as_slice(),
            slices.as_slice(),
            Some(starts.as_slice()),
            errors.as_slice(),
        )
    };
    let mut value = no_mistakes_postgres_sql::migration::extract_from_parsed_with_failures(
        source, schema, &functions, gaps, sources, locations,
    );
    if plan.postgres_sql_failure_lines {
        value.unanalyzable_sql_lines = no_mistakes_postgres_sql::parse::statement_failure_lines(
            source,
            prepared.tokens(),
            failures,
        );
    }
    if plan.postgres_query_complexity {
        let marker_tokens = prepared.tokens();
        value.query_marker_tokens_unavailable = marker_tokens.is_empty();
        value.complex_queries = no_mistakes_postgres_sql::migration::collect_query_complexity(
            statements,
            &tokens,
            locs,
            marker_tokens,
        );
    }
    if plan.postgres_catalog_usage && gaps.is_empty() {
        value.catalog_usage =
            no_mistakes_postgres_sql::usage::SqlCatalogUsage::collect_with_routines(schema).map(
                |mut usage| {
                    usage.record_function_calls(&functions);
                    usage
                },
            );
    }
    value.set_path(path.to_path_buf());
    value.set_rollback_lines(rollback);
    Arc::new(value)
}
