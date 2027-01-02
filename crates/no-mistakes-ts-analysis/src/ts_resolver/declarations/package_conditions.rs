use crate::source_access::{JsonLoadError, SourceAccess};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

type Version = (u64, u64);

pub(super) fn compiler_search_root<'a>(importer: &'a Path, consumer_root: &'a Path) -> &'a Path {
    let Some(parent) = importer.parent() else {
        return consumer_root;
    };
    let Ok(relative) = parent.strip_prefix(consumer_root) else {
        return consumer_root;
    };
    if relative
        .components()
        .any(|component| component.as_os_str() == "node_modules")
    {
        return consumer_root;
    }
    parent
}

pub(super) fn canonical_compiler_root(importer: &Path, consumer_root: &Path) -> PathBuf {
    let importer = std::fs::canonicalize(importer)
        .ok()
        .unwrap_or_else(|| importer.to_path_buf());
    compiler_search_root(&importer, consumer_root).to_path_buf()
}

pub(super) fn compiler_version(
    consumer_root: &Path,
    sources: &dyn SourceAccess,
) -> Option<Version> {
    // Stop at the first present/failed manifest; invalid nearer metadata must
    // never select an unrelated ancestor compiler. Missing manifests may ascend.
    consumer_root.ancestors()
        .map(|directory| {
            sources.parse_json_path(&no_mistakes_invocation::RepoPath::resolve_os_path(
                directory,
                "node_modules/typescript/package.json",
            ))
        })
        .find(|result| !matches!(result, Err(JsonLoadError::Io(error)) if error.kind() == ErrorKind::NotFound))
        .and_then(Result::ok)
        .and_then(|manifest| {
            let text = manifest.get("version")?.as_str()?;
            let parts: Vec<_> = text.split('.').collect();
            let [major, minor, patch] = parts.as_slice() else { return None; };
            let version = (major.parse().ok()?, minor.parse().ok()?);
            patch.parse::<u64>().ok()?;
            Some(version)
        })
}

pub(super) fn applicable(range: &str, version: impl FnOnce() -> Option<Version>) -> Option<bool> {
    let (operator, bound) = ["<=", ">=", "<", ">", "="]
        .into_iter()
        .find_map(|operator| range.strip_prefix(operator).map(|bound| (operator, bound)))?;
    let (major, minor) = bound.split_once('.')?;
    let bound: Version = (major.parse().ok()?, minor.parse().ok()?);
    let version = version()?;
    Some(match operator {
        "<=" => version <= bound,
        ">=" => version >= bound,
        "<" => version < bound,
        ">" => version > bound,
        _ => version == bound,
    })
}
