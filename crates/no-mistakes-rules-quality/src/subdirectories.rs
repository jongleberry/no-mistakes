use anyhow::Result;
use globset::GlobBuilder;
use no_mistakes_rule_kernel::{
    finding::RuleFinding,
    paths::{relative_slash_path, resolve},
};
use serde::Deserialize;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

pub const RULE_ID: &str = "require-files-in-subdirs";

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct PackageSpec {
    pub root: PathBuf,
    pub required_files: Vec<String>,
    pub require_any_of: Vec<Vec<String>>,
}

pub fn check_subdir(
    root: &Path,
    subdir: &Path,
    spec: &PackageSpec,
    files: &[PathBuf],
    file_set: &HashSet<&PathBuf>,
    findings: &mut Vec<RuleFinding>,
) -> Result<()> {
    let rel = relative_slash_path(root, subdir);

    for required in &spec.required_files {
        if !pattern_matches(subdir, required, files, file_set)? {
            findings.push(RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: rel.clone(),
                line: 1,
                message: format!("{rel}: missing required file: {required}"),
                import: None,
                target: Some(required.clone()),
            });
        }
    }

    for group in &spec.require_any_of {
        let any_match = group_matches(subdir, group, files, file_set)?;
        if !any_match {
            let group_str = group.join(", ");
            findings.push(RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: rel.clone(),
                line: 1,
                message: format!("{rel}: missing required file: {group_str}"),
                import: None,
                target: Some(group_str),
            });
        }
    }
    Ok(())
}

fn pattern_matches(
    subdir: &Path,
    pattern: &str,
    files: &[PathBuf],
    file_set: &HashSet<&PathBuf>,
) -> Result<bool> {
    if is_glob(pattern) {
        let glob = GlobBuilder::new(pattern.trim_start_matches("./"))
            .literal_separator(true)
            .build()?
            .compile_matcher();
        return Ok(files.iter().any(|f| {
            f.strip_prefix(subdir)
                .ok()
                .map(|rel| relative_slash_path(Path::new(""), rel))
                .is_some_and(|rel| glob.is_match(rel))
        }));
    }

    let candidate = subdir.join(pattern);
    Ok(file_set.contains(&candidate))
}

fn group_matches(
    subdir: &Path,
    group: &[String],
    files: &[PathBuf],
    file_set: &HashSet<&PathBuf>,
) -> Result<bool> {
    for pattern in group {
        if pattern_matches(subdir, pattern, files, file_set)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn is_glob(pattern: &str) -> bool {
    pattern.contains('*') || pattern.contains('?')
}

pub fn has_matching_test(
    subdir: &Path,
    files: &[PathBuf],
    glob: &globset::GlobMatcher,
    direct_child: bool,
) -> bool {
    files.iter().any(|f| {
        let in_scope = if direct_child {
            f.parent() == Some(subdir)
        } else {
            f.starts_with(subdir)
        };
        in_scope
            && f.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| glob.is_match(n))
    })
}

pub fn first_level_subdirs(
    root: &Path,
    files: &[PathBuf],
    exclude_set: &HashSet<&str>,
) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut subdirs = Vec::new();
    for file in files {
        let Ok(rel) = file.strip_prefix(root) else {
            continue;
        };
        let mut components = rel.components();
        let Some(first) = components.next() else {
            continue;
        };
        // must have at least one more component (i.e. this is not a root-level file)
        if components.next().is_none() {
            continue;
        }
        let name = first.as_os_str().to_str().unwrap_or("");
        if exclude_set.contains(name) {
            continue;
        }
        let subdir = resolve(root, Path::new(name));
        if seen.insert(subdir.clone()) {
            subdirs.push(subdir);
        }
    }
    subdirs.sort();
    subdirs
}

#[cfg(test)]
mod tests;
