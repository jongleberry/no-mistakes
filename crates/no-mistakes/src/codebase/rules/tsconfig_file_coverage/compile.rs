use super::{
    AuxiliaryConfig, CompiledAuxiliary, CompiledOptions, Options, ReasonedPath,
    DEFAULT_AUXILIARY_BASENAME,
};
use std::path::Path;

pub(crate) fn compile_options(opts: &Options) -> CompiledOptions {
    let default_basename = opts
        .required_basename
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(DEFAULT_AUXILIARY_BASENAME);
    let mut invalid = Vec::new();
    let mut allow_indices = Vec::new();
    let mut auxiliary_indices = Vec::new();
    let allow = opts
        .allow
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            let compiled = compiled_reasoned("allow", entry, &mut invalid)?;
            allow_indices.push(index);
            Some(compiled)
        })
        .collect();
    let auxiliary = opts
        .auxiliary_configs
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            compile_auxiliary(entry, default_basename, &mut invalid).inspect(|_| {
                auxiliary_indices.push(index);
            })
        })
        .collect();
    CompiledOptions {
        allow,
        allow_indices,
        auxiliary,
        auxiliary_indices,
        invalid,
    }
}

fn compile_auxiliary(
    entry: &AuxiliaryConfig,
    default_basename: &str,
    invalid: &mut Vec<(String, String)>,
) -> Option<CompiledAuxiliary> {
    let path = compiled_path("auxiliaryConfigs", &entry.path, invalid)?;
    Some(CompiledAuxiliary {
        path,
        reason: entry.reason.clone(),
        required_basename: entry
            .required_basename
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .unwrap_or(default_basename)
            .to_string(),
    })
}

fn compiled_reasoned(
    kind: &str,
    entry: &ReasonedPath,
    invalid: &mut Vec<(String, String)>,
) -> Option<ReasonedPath> {
    Some(ReasonedPath {
        path: compiled_path(kind, &entry.path, invalid)?,
        reason: entry.reason.clone(),
    })
}

fn compiled_path(kind: &str, path: &str, invalid: &mut Vec<(String, String)>) -> Option<String> {
    match normalize_rel(path) {
        Some(normalized) => Some(normalized),
        None => {
            invalid.push((kind.to_string(), path.to_string()));
            None
        }
    }
}

pub(crate) fn normalize_rel(path: &str) -> Option<String> {
    let normalized = no_mistakes_invocation::RepoPath::slash_portable_display(Path::new(path));
    if crate::codebase::ts_source::is_portably_absolute_path(Path::new(path)) {
        return None;
    }
    let mut parts = Vec::new();
    for part in normalized.split('/') {
        match part {
            "" | "." => {}
            ".." => return None,
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}
