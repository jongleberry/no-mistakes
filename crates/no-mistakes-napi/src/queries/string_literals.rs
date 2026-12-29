use std::path::PathBuf;

use napi::bindgen_prelude::AsyncTask;
#[cfg(not(test))]
use napi_derive::napi;
use serde::Deserialize;

use crate::async_task::JsonValueTask;
use crate::options::{parse_options_value, to_napi_error, JsonOutputFormat};
use no_mistakes::cli::CompactJsonFormat;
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
    pub(crate) format: JsonOutputFormat,
}

pub(crate) fn build_string_literals_args(options: StringLiteralsOptions) -> StringLiteralsArgs {
    let format = match options.format {
        JsonOutputFormat::Json => CompactJsonFormat::Json,
        JsonOutputFormat::CompactJson => CompactJsonFormat::CompactJson,
    };
    StringLiteralsArgs {
        files: options.files.into_iter().map(PathBuf::from).collect(),
        pattern: options.pattern,
        prefixes: options.prefixes,
        root: options.root.map(PathBuf::from),
        format: Some(format),
        json: matches!(format, CompactJsonFormat::Json),
    }
}

pub(crate) fn string_literals_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let options = parse_options_value::<StringLiteralsOptions>(options)?;
    let compact = options.format == JsonOutputFormat::CompactJson;
    let args = build_string_literals_args(options);
    if compact {
        no_mistakes::codebase::queries::string_literals::run_compact_json(args)
    } else {
        no_mistakes::codebase::queries::string_literals::run_json(args)
    }
    .map_err(to_napi_error)
}
