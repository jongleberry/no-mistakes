use std::path::PathBuf;

use napi::bindgen_prelude::AsyncTask;
#[cfg(not(test))]
use napi_derive::napi;
use serde::Deserialize;

use super::async_task::JsonValueTask;
use super::options::{parse_options_value, to_napi_error};
use no_mistakes::cli::Format;
use no_mistakes::codebase::queries::{
    CallSitesArgs, DeadExportsArgs, ExportsOfArgs, ImportersArgs,
};

json_binding!(importers_json, "importersJson", importers_json_impl);
json_binding!(exports_of_json, "exportsOfJson", exports_of_json_impl);
json_binding!(dead_exports_json, "deadExportsJson", dead_exports_json_impl);
json_binding!(call_sites_json, "callSitesJson", call_sites_json_impl);
json_binding!(
    resolve_check_json,
    "resolveCheckJson",
    resolve_check_json_impl
);

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct ImportersOptions {
    file: String,
    tests: bool,
    root: Option<String>,
    tsconfig: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct ExportsOfOptions {
    file: String,
    no_importers: bool,
    root: Option<String>,
    tsconfig: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct DeadExportsOptions {
    file: String,
    names: Vec<String>,
    root: Option<String>,
    tsconfig: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct CallSitesOptions {
    pub(crate) file: String,
    pub(crate) export_name: String,
    pub(crate) root: Option<String>,
    pub(crate) tsconfig: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct ResolveCheckOptions {
    file: Option<String>,
    files: Option<Vec<String>>,
    root: Option<String>,
    tsconfig: Option<String>,
    format: crate::options::JsonOutputFormat,
}

fn require_file(file: &str) -> napi::Result<()> {
    if file.trim().is_empty() {
        return Err(napi::Error::from_reason("file is required"));
    }
    Ok(())
}

macro_rules! file_query_with_config {
    ($impl_fn:ident, $cfg_fn:ident, $opts:ty, $args:ident, $run:path, $extra_field:ident) => {
        pub(crate) fn $impl_fn(options: serde_json::Value) -> napi::Result<String> {
            $cfg_fn(options, None)
        }
        pub(crate) fn $cfg_fn(
            options: serde_json::Value,
            config: Option<&std::path::Path>,
        ) -> napi::Result<String> {
            let opts = parse_options_value::<$opts>(options)?;
            require_file(&opts.file)?;
            $run(
                $args {
                    file: PathBuf::from(opts.file),
                    $extra_field: opts.$extra_field,
                    root: opts.root.map(PathBuf::from),
                    tsconfig: opts.tsconfig.map(PathBuf::from),
                    format: Some(Format::Json),
                    json: true,
                },
                config,
            )
            .map_err(to_napi_error)
        }
    };
}

file_query_with_config!(
    importers_json_impl,
    importers_json_impl_with_config,
    ImportersOptions,
    ImportersArgs,
    no_mistakes::codebase::queries::importers::run_json_with_config,
    tests
);
file_query_with_config!(
    exports_of_json_impl,
    exports_of_json_impl_with_config,
    ExportsOfOptions,
    ExportsOfArgs,
    no_mistakes::codebase::queries::exports_of::run_json_with_config,
    no_importers
);
file_query_with_config!(
    dead_exports_json_impl,
    dead_exports_json_impl_with_config,
    DeadExportsOptions,
    DeadExportsArgs,
    no_mistakes::codebase::queries::dead_exports::run_json_with_config,
    names
);

pub(crate) fn call_sites_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let options = parse_options_value::<CallSitesOptions>(options)?;
    require_file(&options.file)?;
    if options.export_name.trim().is_empty() {
        return Err(napi::Error::from_reason("exportName is required"));
    }
    no_mistakes::codebase::queries::call_sites::run_json(CallSitesArgs {
        file: PathBuf::from(options.file),
        export_name: options.export_name,
        root: options.root.map(PathBuf::from),
        tsconfig: options.tsconfig.map(PathBuf::from),
        format: Some(Format::Json),
        json: true,
    })
    .map_err(to_napi_error)
}

mod resolve_check;
pub(crate) use resolve_check::{resolve_check_json_impl, resolve_check_json_impl_with_config};

pub mod sql_relations;
pub(crate) use sql_relations::{build_sql_relations_args, SqlRelationsOptions};
pub mod static_call_properties;
pub(crate) use static_call_properties::{
    build_static_call_properties_args, StaticCallPropertiesOptions,
};
pub mod string_literals;
pub(crate) use string_literals::{build_string_literals_args, StringLiteralsOptions};

#[cfg(test)]
mod tests;
