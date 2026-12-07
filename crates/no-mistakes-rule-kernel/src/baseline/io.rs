use super::{validate_baseline_file, BaselineFile, InvalidBaseline};
use crate::paths::is_portably_absolute_path;
use crate::source_access::RuleSources;
use anyhow::{anyhow, ensure, Context, Result};
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

/// Validates and normalizes a repository-relative slash path for a baseline file or entry.
pub fn relative_baseline_path(rule_id: &str, field: &str, raw: &str) -> Result<PathBuf> {
    let invalid = || anyhow!("{rule_id} {field} must be a non-empty repository-relative path");
    if raw.trim().is_empty()
        || raw != raw.trim()
        || is_portably_absolute_path(Path::new(raw))
        || raw.contains('\\')
    {
        return Err(invalid());
    }
    let mut normalized = PathBuf::new();
    for component in Path::new(raw).components() {
        match component {
            Component::Normal(part) => normalized.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(invalid());
            }
        }
    }
    if normalized.as_os_str().is_empty() {
        return Err(invalid());
    }
    Ok(normalized)
}

/// Validates and normalizes a repository-relative `/` path string for a baseline file or entry.
pub fn relative_baseline_slash_path(rule_id: &str, field: &str, raw: &str) -> Result<String> {
    let path = relative_baseline_path(rule_id, field, raw)?;
    Ok(no_mistakes_invocation::RepoPath::slash_os_display(&path))
}

/// Validates and normalizes a repository-relative slash glob pattern.
pub fn relative_glob_path(rule_id: &str, field: &str, raw: &str) -> Result<String> {
    relative_baseline_path(rule_id, field, raw)?;
    let pattern = raw
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .collect::<Vec<_>>()
        .join("/");
    globset::GlobBuilder::new(&pattern)
        .literal_separator(true)
        .build()
        .map_err(|error| {
            anyhow::Error::new(error)
                .context(format!("{rule_id} {field} contains invalid glob `{raw}`"))
        })?;
    Ok(pattern)
}

pub fn parse_baseline_json(rule_id: &str, raw: &str) -> Result<BaselineFile> {
    let doc: BaselineFile = serde_json::from_str(raw).context(InvalidBaseline)?;
    validate_baseline_file(rule_id, &doc).context(InvalidBaseline)?;
    Ok(doc)
}

/// Reads and validates a committed baseline JSON file through the request's `RuleSources`.
pub fn read_baseline_file(
    root: &Path,
    rule_id: &str,
    file: &str,
    sources: &impl RuleSources,
) -> Result<BaselineFile> {
    read_baseline_with(root, rule_id, file, sources, |raw| {
        parse_baseline_json(rule_id, raw)
    })
}

/// Like [`read_baseline_file`], for a rule that parses its own superset of the format.
pub fn read_baseline_with<T>(
    root: &Path,
    rule_id: &str,
    file: &str,
    sources: &impl RuleSources,
    parse: impl FnOnce(&str) -> Result<T>,
) -> Result<T> {
    let rel = relative_baseline_slash_path(rule_id, "baselineFile", file)?;
    let path = no_mistakes_invocation::RepoPath::resolve_os_path(root, &rel);
    let canonical_root = root.canonicalize().context("resolve repository root")?;
    let context = || format!("read {rule_id} baseline `{file}`");
    for ancestor in path.ancestors().take_while(|p| *p != root) {
        match ancestor.canonicalize() {
            Ok(canonical) => {
                ensure!(
                    canonical.starts_with(&canonical_root),
                    "{rule_id} baseline `{file}` resolves outside the repository"
                );
                break;
            }
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => return Err(error).with_context(context),
        }
    }
    let metadata = path.symlink_metadata().with_context(context)?;
    ensure!(
        metadata.is_file(),
        "{rule_id} baseline `{file}` must be a regular file"
    );
    let raw = sources
        .read_path(&path)
        .map_err(|error| anyhow!("{error}"))
        .with_context(context)?;
    parse(&raw).with_context(context)
}
