use std::path::PathBuf;

use napi::bindgen_prelude::AsyncTask;
#[cfg(not(test))]
use napi_derive::napi;
use serde::Deserialize;

use crate::async_task::JsonValueTask;
use crate::options::{parse_options_value, to_napi_error};
use no_mistakes::cli::Format;
use no_mistakes::codebase::queries::StaticCallPropertiesArgs;

json_binding!(
    static_call_properties_json,
    "staticCallPropertiesJson",
    static_call_properties_json_impl
);

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct StaticCallPropertiesOptions {
    files: Vec<String>,
    callees: Vec<Callee>,
    argument: usize,
    properties: Vec<String>,
    root: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Callee {
    name: String,
    from: Option<String>,
}

pub(crate) fn build_static_call_properties_args(
    options: StaticCallPropertiesOptions,
) -> anyhow::Result<StaticCallPropertiesArgs> {
    let callees = options
        .callees
        .into_iter()
        .map(|callee| {
            // `=` separates the module in the command-line form.
            anyhow::ensure!(
                !callee.name.contains('='),
                "invalid callee name `{}`: expected one identifier",
                callee.name
            );
            Ok(match callee.from {
                Some(from) => format!("{}={from}", callee.name),
                None => callee.name,
            })
        })
        .collect::<anyhow::Result<_>>()?;
    Ok(StaticCallPropertiesArgs {
        files: options.files.into_iter().map(PathBuf::from).collect(),
        callees,
        argument: options.argument,
        properties: options.properties,
        root: options.root.map(PathBuf::from),
        format: Some(Format::Json),
        json: true,
    })
}

pub(crate) fn static_call_properties_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let options = parse_options_value::<StaticCallPropertiesOptions>(options)?;
    let args = build_static_call_properties_args(options).map_err(to_napi_error)?;
    no_mistakes::codebase::queries::static_call_properties::run_json(args).map_err(to_napi_error)
}
