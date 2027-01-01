use super::{async_task, AsyncTask};
#[cfg(not(test))]
use napi_derive::napi;
use no_mistakes::codebase::analysis_session::AnalysisSession;
use no_mistakes::codebase::postgres::{
    extract_executed_postgres_sql_with_imports_and_session,
    extract_executed_postgres_sql_with_session, EmbeddedSqlOptions, ExecutedPostgresResolvedImport,
    ExecutedPostgresSource, SchemaCatalog, TrustedSqlTag,
};
use no_mistakes::codebase::postgres::{
    parse_postgres_source, try_parse_postgres_sources, PostgresSqlSource,
};
use no_mistakes::config::v2::Unanalyzable;
use no_mistakes::postgres_idempotent_insert::{evaluate_sql_batch, BatchPolicyOptions, SqlInput};
use serde::Deserialize;
use std::collections::HashMap;

pub(crate) fn parse_postgres_sql_json_impl(value: serde_json::Value) -> napi::Result<String> {
    // Not an untagged enum: its error would not name the unknown field.
    let facts = if value.is_array() {
        let sources = super::options::parse_options_value::<Vec<PostgresSqlSource>>(value)?;
        serde_json::to_string(
            &try_parse_postgres_sources(&sources).map_err(super::async_task::to_napi_error)?,
        )
    } else {
        let source = super::options::parse_options_value::<PostgresSqlSource>(value)?;
        serde_json::to_string(&parse_postgres_source(&source))
    };
    // Source facts contain only JSON-safe primitives and deterministic typed collections.
    Ok(facts.expect("serializable PostgreSQL source facts"))
}

json_binding!(
    parse_postgres_sql_json,
    "parsePostgresSqlJson",
    parse_postgres_sql_json_impl,
    pure
);

fn postgres_table_inventory_json_impl(value: serde_json::Value) -> napi::Result<String> {
    let sources = super::options::parse_options_value::<Vec<PostgresSqlSource>>(value)?;
    let files = try_parse_postgres_sources(&sources).map_err(super::async_task::to_napi_error)?;
    let inventories: Vec<_> = files
        .into_iter()
        .map(|file| file.into_table_inventory())
        .collect();
    serde_json::to_string(&inventories).map_err(super::async_task::to_napi_error)
}

json_binding!(
    postgres_table_inventory_json,
    "postgresTableInventoryJson",
    postgres_table_inventory_json_impl,
    pure
);

mod sql_outputs;

pub(crate) fn postgres_require_matches_json_impl(value: serde_json::Value) -> napi::Result<String> {
    let request = super::options::parse_options_value(value)?;
    let report = no_mistakes::postgres_required_predicates::evaluate_matches(request)
        .map_err(super::async_task::to_napi_error)?;
    serde_json::to_string(&report).map_err(|err| napi::Error::from_reason(err.to_string()))
}

json_binding!(
    postgres_require_matches_json,
    "postgresRequireMatchesJson",
    postgres_require_matches_json_impl,
    pure
);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ExecutedSqlRequest {
    #[serde(default, deserialize_with = "sql_outputs::parse")]
    sql_outputs: Option<Vec<TrustedSqlTag>>,
    sources: Vec<ExecutedPostgresSource>,
    import_specifier: String,
    #[serde(default)]
    executor_names: Vec<String>,
    #[serde(default)]
    extra_executor_names: Option<Vec<String>>,
    #[serde(default)]
    exclude_executor_names: Vec<String>,
    #[serde(default)]
    executor_factory_names: Vec<String>,
    #[serde(default)]
    executor_syntax: no_mistakes::codebase::postgres::ExecutorSyntax,
    #[serde(default)]
    executor_type_names: Vec<String>,
    #[serde(default)]
    trusted_sql_tags: Vec<TrustedSqlTag>,
    #[serde(default)]
    resolve_imports: bool,
    #[serde(default)]
    include_diagnostics: bool,
    #[serde(default)]
    resolved_imports: Vec<ExecutedPostgresResolvedImport>,
}

pub(crate) fn extract_executed_postgres_sql_json_impl(
    value: serde_json::Value,
) -> napi::Result<String> {
    if value.get("executorNames").is_some() && value.get("extraExecutorNames").is_some() {
        return Err(napi::Error::from_reason(
            "executorNames and extraExecutorNames cannot both be set; use extraExecutorNames to extend the defaults",
        ));
    }
    let request = super::options::parse_options_value::<ExecutedSqlRequest>(value)?;
    let mut options =
        EmbeddedSqlOptions::configured(&request.import_specifier, &request.executor_names)
            .with_extra_executor_names(request.extra_executor_names.as_deref())
            .with_exclude_executor_names(&request.exclude_executor_names)
            .with_executor_syntax(&request.executor_syntax)
            .with_scoped_executors(
                &request.executor_factory_names,
                &request.executor_type_names,
            )
            .with_trusted_sql_tags(&request.trusted_sql_tags);
    options.sql_output_helpers = request.sql_outputs;
    let session = AnalysisSession::disabled();
    if !request.resolve_imports && !request.resolved_imports.is_empty() {
        return Err(napi::Error::from_reason(
            "resolvedImports requires resolveImports: true".to_string(),
        ));
    }
    let report = if request.resolve_imports {
        extract_executed_postgres_sql_with_imports_and_session(
            &request.sources,
            &options,
            &request.resolved_imports,
            &session,
        )
    } else {
        extract_executed_postgres_sql_with_session(&request.sources, &options, &session)
    }
    .map_err(|error| napi::Error::from_reason(error.to_string()))?;
    let serialized = if request.include_diagnostics || report.sql_outputs.is_some() {
        serde_json::to_string(&report)
    } else {
        serde_json::to_string(&report.statements)
    };
    serialized.map_err(|error| napi::Error::from_reason(error.to_string()))
}

json_binding!(
    extract_executed_postgres_sql_json,
    "extractExecutedPostgresSqlJson",
    extract_executed_postgres_sql_json_impl,
    pure
);

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct IdempotentInsertBatchRequest {
    inputs: Vec<SqlInput>,
    catalog: serde_json::Value,
    #[serde(default)]
    replay_safe_trigger_functions: Vec<String>,
    #[serde(default)]
    trigger_written_columns: HashMap<String, Vec<String>>,
    #[serde(default = "default_true")]
    check_convergence: bool,
    #[serde(default = "default_true")]
    check_volatility: bool,
    #[serde(default = "default_true")]
    check_arbiter: bool,
    #[serde(default = "default_true")]
    check_triggers: bool,
    #[serde(default = "default_true")]
    check_generated: bool,
    #[serde(default)]
    unanalyzable: Option<Unanalyzable>,
    #[serde(default)]
    unanalyzable_sql: Option<String>,
}

pub(crate) fn postgres_idempotent_insert_json_impl(
    value: serde_json::Value,
) -> napi::Result<String> {
    let request = super::options::parse_options_value::<IdempotentInsertBatchRequest>(value)?;
    let catalog = SchemaCatalog::from_json_value("<catalog>", request.catalog)
        .map_err(|error| napi::Error::from_reason(error.to_string()))?;
    let options = BatchPolicyOptions {
        replay_safe_trigger_functions: request.replay_safe_trigger_functions,
        trigger_written_columns: request.trigger_written_columns,
        check_convergence: request.check_convergence,
        check_volatility: request.check_volatility,
        check_arbiter: request.check_arbiter,
        check_triggers: request.check_triggers,
        check_generated: request.check_generated,
        unanalyzable: request.unanalyzable,
        unanalyzable_sql: request.unanalyzable_sql,
    };
    let report = evaluate_sql_batch(&request.inputs, &catalog, &options)
        .map_err(|error| napi::Error::from_reason(error.to_string()))?;
    serde_json::to_string(&report).map_err(|error| napi::Error::from_reason(error.to_string()))
}

json_binding!(
    postgres_idempotent_insert_json,
    "postgresIdempotentInsertJson",
    postgres_idempotent_insert_json_impl,
    pure
);

#[cfg(test)]
mod tests;
