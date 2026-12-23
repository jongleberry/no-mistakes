use std::path::PathBuf;

use napi::bindgen_prelude::AsyncTask;
#[cfg(not(test))]
use napi_derive::napi;
use serde::Deserialize;

use crate::async_task::JsonValueTask;
use crate::options::{parse_options_value, to_napi_error};
use no_mistakes::cli::Format;
use no_mistakes::codebase::queries::StringLiteralsArgs;

json_binding!(
    string_literals_json,
    "stringLiteralsJson",
    string_literals_json_impl
);

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct StringLiteralsOptions {
    files: Vec<String>,
    pattern: Option<String>,
    prefixes: Vec<String>,
    root: Option<String>,
}

pub(crate) fn build_string_literals_args(options: StringLiteralsOptions) -> StringLiteralsArgs {
    StringLiteralsArgs {
        files: options.files.into_iter().map(PathBuf::from).collect(),
        pattern: options.pattern,
        prefixes: options.prefixes,
        root: options.root.map(PathBuf::from),
        format: Some(Format::Json),
        json: true,
    }
}

pub(crate) fn string_literals_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let options = parse_options_value::<StringLiteralsOptions>(options)?;
    no_mistakes::codebase::queries::string_literals::run_json(build_string_literals_args(options))
        .map_err(to_napi_error)
}
