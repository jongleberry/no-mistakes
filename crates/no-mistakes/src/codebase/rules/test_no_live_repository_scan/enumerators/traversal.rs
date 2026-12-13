use super::{fs_enumerator_name, glob_target, is_import_meta_glob, FS_MODULES};
use crate::codebase::dependencies::graph::{KnownCallTargetRef, ResolvedCallSite};
use crate::codebase::ts_source::module_facts::arguments::{ArgumentValue, ArgumentValues};

/// Whether a lexically flat scan stays flat under the API's traversal options.
pub(in super::super) fn has_flat_traversal(
    site: &ResolvedCallSite,
    arguments: Option<&ArgumentValues>,
    options_absent: bool,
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
                let disabled = |key, default| match options {
                    None => default,
                    Some(ArgumentValue::Unknown) if options_absent => default,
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
                        matches!(
                            options,
                            Some(ArgumentValue::Scalar(serde_json::Value::String(_)))
                        ) || disabled("recursive", true)
                    }
                    "glob" => disabled("matchBase", true),
                    "fast-glob" => disabled("baseNameMatch", true),
                    "globby" => {
                        disabled("expandDirectories", false) && disabled("baseNameMatch", true)
                    }
                    "tinyglobby" => disabled("expandDirectories", false),
                    _ => false,
                }
            }))
}

pub(in super::super) fn node_callback_glob(
    site: &ResolvedCallSite,
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
) -> bool {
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
