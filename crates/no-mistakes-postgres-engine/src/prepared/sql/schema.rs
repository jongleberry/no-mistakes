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
    let mut value = no_mistakes_postgres_sql::migration::extract_from_parsed_with_failures(
        source, statements, &functions, failures, &tokens, locs,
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
    if plan.postgres_catalog_usage && failures.is_empty() {
        value.catalog_usage =
            no_mistakes_postgres_sql::usage::SqlCatalogUsage::collect_with_routines(statements)
                .map(|mut usage| {
                    usage.record_function_calls(&prepared.functions());
                    usage
                });
    }
    value.set_path(path.to_path_buf());
    value.set_rollback_lines(
        no_mistakes_postgres_sql::rollback_sections::rollback_sections(prepared.tokens()),
    );
    Arc::new(value)
}
