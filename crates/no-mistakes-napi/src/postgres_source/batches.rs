use crate::{async_task::to_napi_error, options::parse_options_value};
use no_mistakes::codebase::postgres::{try_parse_postgres_sources, PostgresSqlSource};

pub(super) fn postgres_table_inventory_json_impl(value: serde_json::Value) -> napi::Result<String> {
    let sources = parse_options_value::<Vec<PostgresSqlSource>>(value)?;
    let files = try_parse_postgres_sources(&sources).map_err(to_napi_error)?;
    let inventories: Vec<_> = files
        .into_iter()
        .map(|file| file.into_table_inventory())
        .collect();
    serde_json::to_string(&inventories).map_err(to_napi_error)
}

pub(super) fn postgres_require_matches_json_impl(value: serde_json::Value) -> napi::Result<String> {
    let request = parse_options_value(value)?;
    let report = no_mistakes::postgres_required_predicates::evaluate_matches(request)
        .map_err(to_napi_error)?;
    serde_json::to_string(&report).map_err(|err| napi::Error::from_reason(err.to_string()))
}
