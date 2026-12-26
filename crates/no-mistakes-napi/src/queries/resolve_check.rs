use super::{require_file, ResolveCheckOptions};
use crate::options::{parse_options_value, to_napi_error};
use no_mistakes::cli::Format;
use no_mistakes::codebase::queries::ResolveCheckArgs;
use std::path::PathBuf;

pub(crate) fn resolve_check_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let options = parse_options_value::<ResolveCheckOptions>(options)?;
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
        format: Some(Format::Json),
        json: true,
    };
    if batch {
        no_mistakes::codebase::queries::resolve_check::run_json_batch(args)
    } else {
        no_mistakes::codebase::queries::resolve_check::run_json(args)
    }
    .map_err(to_napi_error)
}
