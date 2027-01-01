use super::{fs_enumerator_name, glob_target, is_import_meta_glob, FS_MODULES};
use no_mistakes_core::codebase::dependencies::graph::{KnownCallTargetRef, ResolvedCallSite};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::codebase::ts_source::module_facts::arguments::{
    ArgumentValue, ArgumentValues,
};

/// Whether a lexically flat scan stays flat under the API's traversal options.
pub(in super::super) fn has_flat_traversal(
    site: &ResolvedCallSite,
    arguments: Option<&ArgumentValues>,
    facts: Option<&TsFileFacts>,
) -> bool {
    is_import_meta_glob(site)
        || (!site.has_unknown_target()
            && !site.targets().is_empty()
            && site.targets().all(|candidate| {
                let KnownCallTargetRef::ModuleExport {
                    specifier,
                    export_path,
                    ..
                } = candidate.target
                else {
                    return false;
                };
                let module = specifier.strip_prefix("node:").unwrap_or(specifier);
                if FS_MODULES.contains(&module) && glob_target(candidate.target) {
                    return true;
                }
                let Some(arguments) = arguments else {
                    return false;
                };
                if arguments.spread_from.is_some_and(|index| index <= 1) {
                    return false;
                }
                let options = arguments.values.get(1);
                let absent = |key| {
                    facts
                        .is_some_and(|ts| super::super::assets::absent_option(ts, site.offset, key))
                };
                let disabled = |key, default| match options {
                    None => default,
                    Some(ArgumentValue::Unknown) if absent(None) => default,
                    Some(ArgumentValue::Object(options)) => match options.get(key) {
                        None => default,
                        Some(value) => {
                            matches!(value, ArgumentValue::Scalar(serde_json::Value::Bool(false)))
                        }
                    },
                    _ => false,
                };
                match module {
                    "fs" | "fs/promises" | "fs-extra" => {
                        // Configured exports can use the second argument for a destination.
                        let path = export_path.strip_prefix("default.").unwrap_or(export_path);
                        if !matches!(
                            fs_enumerator_name(module, path),
                            Some("readdir" | "readdirSync" | "opendir" | "opendirSync")
                        ) {
                            return false;
                        }
                        disabled("recursive", true)
                            || flat_fs_default(module, path, options, facts, site.offset)
                    }
                    "glob" => {
                        disabled("matchBase", true)
                            || arguments.values.first().is_some_and(qualified_pattern)
                    }
                    "fast-glob" => disabled("baseNameMatch", true),
                    "globby" => {
                        disabled("expandDirectories", false) && disabled("baseNameMatch", true)
                    }
                    "tinyglobby" => disabled("expandDirectories", false),
                    _ => false,
                }
            }))
}

pub(in super::super) fn node_callback_glob(site: &ResolvedCallSite, facts: &TsFileFacts) -> bool {
    super::super::owned::path_provenance(facts)
        .is_some_and(|p| p.second_arg_callbacks.contains(&site.offset))
        && super::uses_glob_cwd(site)
        && site.targets().all(|candidate| {
            matches!(
                candidate.target,
                KnownCallTargetRef::ModuleExport {
                    specifier: "fs" | "node:fs",
                    export_path: "glob" | "default.glob",
                    ..
                }
            )
        })
}

// npm glob decides whether to rewrite a basename before applying cwd.
fn qualified_pattern(value: &ArgumentValue) -> bool {
    match value {
        ArgumentValue::Scalar(serde_json::Value::String(pattern)) => pattern.contains('/'),
        ArgumentValue::Array(patterns) => {
            !patterns.is_empty() && patterns.iter().all(qualified_pattern)
        }
        _ => false,
    }
}

fn flat_fs_default(
    module: &str,
    path: &str,
    options: Option<&ArgumentValue>,
    facts: Option<&TsFileFacts>,
    offset: u32,
) -> bool {
    use serde_json::Value;
    match options {
        Some(ArgumentValue::Scalar(Value::Null | Value::String(_))) => true,
        Some(ArgumentValue::Object(map)) => {
            matches!(
                map.get("recursive"),
                Some(ArgumentValue::Scalar(Value::Null))
            ) || facts.is_some_and(|ts| {
                super::super::assets::absent_option(ts, offset, Some("recursive"))
            })
        }
        _ => {
            module == "fs"
                && matches!(path, "readdir" | "opendir")
                && facts
                    .and_then(super::super::owned::path_provenance)
                    .is_some_and(|p| p.second_arg_callbacks.contains(&offset))
        }
    }
}
