use super::{require_file, ResolveCheckOptions};
use crate::options::{parse_options_value, to_napi_error, JsonOutputFormat};
use no_mistakes::cli::CompactJsonFormat;
use no_mistakes::codebase::queries::ResolveCheckArgs;
use std::path::PathBuf;

pub(crate) fn resolve_check_json_impl(options: serde_json::Value) -> napi::Result<String> {
    resolve_check_json_impl_with_config(options, None)
}

pub(crate) fn resolve_check_json_impl_with_config(
    options: serde_json::Value,
    config: Option<&std::path::Path>,
) -> napi::Result<String> {
    let options = parse_options_value::<ResolveCheckOptions>(options)?;
    let compact = options.format == JsonOutputFormat::CompactJson;
    let (files, batch) = match (options.file, options.files) {
        (Some(file), None) => {
            require_file(&file)?;
            (vec![PathBuf::from(file)], false)
        }
        (None, Some(files)) => {
            if files.is_empty() {
                return Err(napi::Error::from_reason(
                    "files must contain at least one path",
                ));
            }
            if files.iter().any(|file| file.trim().is_empty()) {
                return Err(napi::Error::from_reason(
                    "files must not contain an empty path",
                ));
            }
            (files.into_iter().map(PathBuf::from).collect(), true)
        }
        _ => {
            return Err(napi::Error::from_reason(
                "exactly one of file or files is required",
            ))
        }
    };
    let args = ResolveCheckArgs {
        files,
        root: options.root.map(PathBuf::from),
        tsconfig: options.tsconfig.map(PathBuf::from),
        format: Some(if compact {
            CompactJsonFormat::CompactJson
        } else {
            CompactJsonFormat::Json
        }),
        json: !compact,
    };
    match (batch, compact) {
        (true, true) => {
            no_mistakes::codebase::queries::resolve_check::run_compact_json_batch_with_config(
                args, config,
            )
        }
        (true, false) => {
            no_mistakes::codebase::queries::resolve_check::run_json_batch_with_config(args, config)
        }
        (false, true) => {
            no_mistakes::codebase::queries::resolve_check::run_compact_json_with_config(
                args, config,
            )
        }
        (false, false) => {
            no_mistakes::codebase::queries::resolve_check::run_json_with_config(args, config)
        }
    }
    .map_err(to_napi_error)
}

#[cfg(test)]
mod tests;
