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

        (
            kept.as_slice(),
            slices.as_slice(),
            Some(starts.as_slice()),
            errors.as_slice(),
        )
    };
    // Dynamic DDL is extracted from source spans. Blank rollback lines at
    // their original byte offsets using the tokenizer's section boundaries.
    let mut sql = std::borrow::Cow::Borrowed(source);
    if !rollback.is_empty() {
        let mut offset = 0;
        for (index, line) in source.split_inclusive('\n').enumerate() {
            if !forward(index + 1) {
                let end = offset + line.trim_end_matches(['\r', '\n']).len();
                sql.to_mut()
                    .replace_range(offset..end, &" ".repeat(end - offset));
            }
            offset += line.len();
        }
    }
    use no_mistakes_postgres_sql::migration::extract_from_parsed_with_failures as extract;
    let auxiliary = if rollback.is_empty() {
        functions.as_slice()
    } else {
        &[]
    };
    let mut value = extract(&sql, schema, auxiliary, gaps, sources, locations);
    if !rollback.is_empty() {
        // Rollbacks must still obey script policies. Reuse the full AST,
        // including transaction boundaries, without changing the live schema.
        let script = extract(source, statements, &functions, failures, &tokens, locs);
        // Identifier checks leave stored routine bodies opaque even when
        // the only routine in the full script belongs to Down.
        if let Some(script_ddl) = script.ddl_projection {
            if value.ddl_projection.is_none() {
                value.ddl_projection = Some(Box::new(value.clone()));
            }
            if let Some(ddl) = &mut value.ddl_projection {
                ddl.declared_identifiers = script_ddl.declared_identifiers;
                ddl.script_gaps = Some(script_ddl.unanalyzable_statements);
            }
        }
        value.script_gaps = Some(script.unanalyzable_statements);
        value.function_calls = script.function_calls;
        functions.retain(|call| forward(call.line));
        value.statement_kinds = script.statement_kinds;
        value.setting_uses = script.setting_uses;
        value.clause_uses = script.clause_uses;
        value.single_statement_transactions = script.single_statement_transactions;
        value.trigger_row_lock_lines = script.trigger_row_lock_lines;
        value.declared_identifiers = script.declared_identifiers;
    }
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
