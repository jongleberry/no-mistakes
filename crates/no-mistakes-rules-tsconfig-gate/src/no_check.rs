//! Prepared-source resolution of effective `compilerOptions.noCheck` values.
//!
//! This rule needs only one compiler option, so it deliberately does not build
//! another tsconfig catalog. It follows local `extends` files through the
//! request's `SourceStore`, preserving one read/cache identity for the check.

use no_mistakes_rule_kernel::paths::{normalize_path, relative_slash_path, resolve};
use no_mistakes_rule_kernel::source_access::RuleSources;
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

#[doc(hidden)]
pub trait NoCheckSources: RuleSources + Sync {
    fn contains_normalized_path(&self, normalized_path: &Path) -> bool;
}

/// Return projects whose gate commands cannot prove full typechecking.
///
/// A literal effective `noCheck: true` is non-enforcing. Unresolved configs are
/// left to TypeScript itself: a read or parse failure makes `tsc` fail rather
/// than silently accepting ordinary type errors.
#[doc(hidden)]
pub fn non_enforcing_tsconfigs(
    root: &Path,
    tracked: &BTreeSet<String>,
    sources: &impl NoCheckSources,
) -> BTreeSet<String> {
    project_facts(root, tracked, sources).0
}

pub type References = std::collections::BTreeMap<String, Vec<String>>;

pub fn project_facts(
    root: &Path,
    tracked: &BTreeSet<String>,
    sources: &impl NoCheckSources,
) -> (BTreeSet<String>, References) {
    use rayon::prelude::*;
    let facts: Vec<_> = tracked
        .par_iter()
        .map(|project| {
            let mut references = Vec::new();
            let disabled = effective_no_check(
                root,
                &resolve(root, Path::new(project)),
                sources,
                &mut HashSet::new(),
                &mut references,
            );
            (
                project.clone(),
                matches!(disabled, Ok(Some(true))),
                references,
            )
        })
        .collect();
    let mut disabled = BTreeSet::new();
    let mut graph = References::new();
    for (project, flag, references) in facts {
        if flag {
            disabled.insert(project.clone());
        }
        graph.insert(project, references);
    }
    (disabled, graph)
}

fn effective_no_check(
    root: &Path,
    path: &Path,
    sources: &impl NoCheckSources,
    loading: &mut HashSet<PathBuf>,
    references: &mut Vec<String>,
) -> Result<Option<bool>, ()> {
    let path = normalize_path(path);
    if !loading.insert(path.clone()) {
        return Err(());
    }
    let result = effective_no_check_inner(root, &path, sources, loading, references);
    loading.remove(&path);
    result
}

fn effective_no_check_inner(
    root: &Path,
    path: &Path,
    sources: &impl NoCheckSources,
    loading: &mut HashSet<PathBuf>,
    references: &mut Vec<String>,
) -> Result<Option<bool>, ()> {
    let source = sources.read_path(path).map_err(|_| ())?;
    let parsed: Option<serde_json::Value> =
        jsonc_parser::parse_to_serde_value(&source, &jsonc_parser::ParseOptions::default())
            .map_err(|_| ())?;
    let value = parsed.unwrap_or(serde_json::Value::Null);
    let dir = path.parent().ok_or(())?;
    if loading.len() == 1 {
        let refs = value.get("references").and_then(|v| v.as_array());
        for entry in refs.into_iter().flatten() {
            if let Some(raw) = entry.get("path").and_then(|v| v.as_str()) {
                let target = normalize_path(&dir.join(raw));
                if target.starts_with(root) {
                    references.push(relative_slash_path(root, &target));
                }
            }
        }
    }
    let mut inherited = None;
    for extends in extends_values(&value)? {
        let extended = resolve_extends(root, dir, &extends, sources)?;
        if let Some(value) = effective_no_check(root, &extended, sources, loading, references)? {
            inherited = Some(value);
        }
    }
    Ok(own_no_check(&value)?.or(inherited))
}

fn extends_values(value: &serde_json::Value) -> Result<Vec<String>, ()> {
    match value.get("extends") {
        None => Ok(Vec::new()),
        Some(serde_json::Value::String(path)) => Ok(vec![path.clone()]),
        Some(serde_json::Value::Array(paths)) => paths
            .iter()
            .map(|path| path.as_str().map(ToString::to_string).ok_or(()))
            .collect(),
        Some(_) => Err(()),
    }
}

fn expand_config_dir_prefix(dir: &Path, extends: &str) -> Option<PathBuf> {
    let rest = extends.strip_prefix("${configDir}")?;
    if rest.is_empty() {
        return Some(normalize_path(dir));
    }
    let rest = rest.strip_prefix('/').or_else(|| rest.strip_prefix('\\'))?;
    Some(normalize_path(&dir.join(rest)))
}

fn resolve_extends(
    root: &Path,
    dir: &Path,
    extends: &str,
    sources: &impl NoCheckSources,
) -> Result<PathBuf, ()> {
    let candidate = if let Some(path) = expand_config_dir_prefix(dir, extends) {
        path
    } else if extends.starts_with('.') {
        normalize_path(&dir.join(extends))
    } else {
        return resolve_package_extends(root, dir, extends, sources);
    };
    if candidate.extension() == Some(std::ffi::OsStr::new("json"))
        || sources.contains_normalized_path(&candidate)
    {
        return Ok(candidate);
    }
    let mut file = candidate.as_os_str().to_os_string();
    file.push(".json");
    Ok(PathBuf::from(file))
}

fn resolve_package_extends(
    root: &Path,
    dir: &Path,
    extends: &str,
    sources: &impl NoCheckSources,
) -> Result<PathBuf, ()> {
    let mut current = Some(dir);
    while let Some(base) = current.filter(|base| base.starts_with(root)) {
        let candidate = normalize_path(&base.join("node_modules").join(extends));
        let mut json = candidate.as_os_str().to_os_string();
        json.push(".json");
        for config in [
            candidate.clone(),
            PathBuf::from(json),
            candidate.join("tsconfig.json"),
        ] {
            if sources.read_path(&config).is_ok() {
                return Ok(config);
            }
        }
        current = base.parent();
    }
    Err(())
}

fn own_no_check(value: &serde_json::Value) -> Result<Option<bool>, ()> {
    let Some(compiler_options) = value.get("compilerOptions") else {
        return Ok(None);
    };
    let compiler_options = compiler_options.as_object().ok_or(())?;
    match compiler_options.get("noCheck") {
        None => Ok(None),
        Some(serde_json::Value::Bool(value)) => Ok(Some(*value)),
        Some(_) => Err(()),
    }
}
