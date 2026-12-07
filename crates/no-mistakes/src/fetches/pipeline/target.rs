use anyhow::Result;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub(crate) struct TargetSpec {
    pub(crate) raw: String,
    pub(crate) file: Option<PathBuf>,
}

pub(crate) fn resolve_target_file(root: &Path, target: &str) -> Result<PathBuf> {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        anyhow::bail!("target path cannot be empty");
    }

    let candidate = if Path::new(trimmed).is_absolute() {
        Path::new(trimmed).to_path_buf()
    } else {
        root.join(trimmed)
    };
    if !candidate.is_file() {
        anyhow::bail!("target path is not a file: {}", candidate.display());
    }
    Ok(candidate.canonicalize()?)
}

pub(crate) fn normalize_target_pattern(target: &str) -> Option<String> {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return None;
    }

    Some(if trimmed.starts_with('/') {
        trimmed.to_string()
    } else {
        format!("/{trimmed}")
    })
}

pub(crate) fn route_matches_target(route_pattern: &str, target_raw: &str) -> bool {
    let Some(normalized_target) = normalize_target_pattern(target_raw) else {
        return false;
    };

    if normalized_target == "/" {
        return route_pattern == "/";
    }

    if normalized_target.ends_with('/') {
        let prefix = format!("{}/", normalized_target.trim_end_matches('/'));
        return route_pattern.starts_with(&prefix);
    }

    route_pattern == normalized_target
}

pub(crate) fn resolve_targets(
    base_root: &Path,
    root: &Path,
    targets: &[String],
) -> Result<Vec<TargetSpec>> {
    let mut target_specs = Vec::new();
    let mut unique_targets = HashSet::new();
    for target in targets {
        if unique_targets.insert(target.clone()) {
            // Targets that look like route patterns (e.g. "/users") won't resolve as files;
            // that's expected — `file: None` causes route-pattern matching downstream.
            let file = resolve_target_file(root, target)
                .or_else(|_| resolve_target_file(base_root, target))
                .ok();
            target_specs.push(TargetSpec {
                raw: target.clone(),
                file,
            });
        }
    }
    Ok(target_specs)
}
