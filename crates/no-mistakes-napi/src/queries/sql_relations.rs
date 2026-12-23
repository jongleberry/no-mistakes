use std::path::PathBuf;

use napi::bindgen_prelude::AsyncTask;
#[cfg(not(test))]
use napi_derive::napi;
use serde::Deserialize;

use crate::async_task::JsonValueTask;
use crate::options::{parse_options_value, to_napi_error};
use no_mistakes::cli::Format;
use no_mistakes::codebase::queries::SqlRelationsArgs;

json_binding!(
    sql_relations_json,
    "sqlRelationsJson",
    sql_relations_json_impl
);

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SqlRelationsOptions {
    files: Vec<String>,
    sql_tags: Vec<SqlTag>,
    relations: Vec<String>,
    root: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SqlTag {
    module: String,
    name: String,
}

pub(crate) fn build_sql_relations_args(options: SqlRelationsOptions) -> SqlRelationsArgs {
    SqlRelationsArgs {
        files: options.files.into_iter().map(PathBuf::from).collect(),
        sql_tags: options
            .sql_tags
            .into_iter()
            .map(|tag| format!("{}#{}", tag.module, tag.name))
            .collect(),
        relations: options.relations,
        root: options.root.map(PathBuf::from),
        format: Some(Format::Json),
        json: true,
    }
}

pub(crate) fn sql_relations_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let options = parse_options_value::<SqlRelationsOptions>(options)?;
    no_mistakes::codebase::queries::sql_relations::run_json(build_sql_relations_args(options))
        .map_err(to_napi_error)
}
