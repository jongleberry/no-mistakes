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
    sql_tags: Vec<SqlSelector>,
    sql_identifier_helpers: Vec<no_mistakes::config::v2::schema::SqlIdentifierHelper>,
    sql_constants: Vec<SqlSelector>,
    import_specifier: Option<String>,
    executor_names: Option<Vec<String>>,
    extra_executor_names: Option<Vec<String>>,
    exclude_executor_names: Option<Vec<String>>,
    executor_factory_names: Option<Vec<String>>,
    executor_type_names: Option<Vec<String>>,
    relations: Vec<String>,
    root: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SqlSelector {
    module: String,
    name: String,
}

pub(crate) fn build_sql_relations_args(options: SqlRelationsOptions) -> SqlRelationsArgs {
    SqlRelationsArgs {
        files: options.files.into_iter().map(PathBuf::from).collect(),
        sql_identifier_helpers: options.sql_identifier_helpers,
        sql_tags: options
            .sql_tags
            .into_iter()
            .map(|tag| format!("{}#{}", tag.module, tag.name))
            .collect(),
        sql_constants: options
            .sql_constants
            .into_iter()
            .map(|selector| format!("{}#{}", selector.module, selector.name))
            .collect(),
        import_specifier: options.import_specifier,
        executor_names: options.executor_names,
        extra_executor_names: options.extra_executor_names,
        exclude_executor_names: options.exclude_executor_names,
        executor_factory_names: options.executor_factory_names,
        executor_type_names: options.executor_type_names,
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

#[test]
fn append_contract_cli_and_node_keep_unread_appends() {
    use clap::Parser;
    use no_mistakes::codebase::queries::sql_relations;
    use serde_json::Value;
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/sql-relations/identifier");
    let mut args = SqlRelationsArgs::try_parse_from([
        "sql-relations",
        "--sql-tag",
        "sql-template-strings#default",
        "--import-specifier",
        "db",
        "--sql-identifier-helper",
        "./helpers.mts#assertWhitelistedSqlIdentifier:0",
        "demo.mts",
    ])
    .unwrap();
    args.root = Some(root);
    let report: Value = serde_json::from_str(&sql_relations::run_json(args).unwrap()).unwrap();
    assert_eq!(report["dynamicRelations"].as_array().unwrap().len(), 2);
    assert_eq!(report["unresolved"].as_array().unwrap().len(), 3);
    assert!(SqlRelationsArgs::try_parse_from([
        "sql-relations",
        "--sql-identifier-helper",
        "bad",
        "demo.mts"
    ])
    .is_err());
}
