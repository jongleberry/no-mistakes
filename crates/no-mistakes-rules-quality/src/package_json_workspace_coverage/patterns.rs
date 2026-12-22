use super::RULE_ID;
use no_mistakes_rule_kernel::finding::RuleFinding;

use anyhow::Result;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::workspace_glob::{
    split_workspace_pattern, WorkspaceGlob, WorkspaceGlobSet,
};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub fn config_finding(file: &str, detail: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line: 1,
        message: format!("{file}: {detail}"),
        import: None,
        target: None,
    }
}

pub fn workspace_config_file(root: &Path, files: &[PathBuf]) -> String {
    let pnpm = no_mistakes_rule_kernel::paths::normalize_path(
        &no_mistakes_rule_kernel::paths::resolve(root, Path::new("pnpm-workspace.yaml")),
    );
    if files
        .iter()
        .any(|path| no_mistakes_rule_kernel::paths::normalize_path(path) == pnpm)
    {
        "pnpm-workspace.yaml".to_string()
    } else {
        "package.json".to_string()
    }
}

pub fn package_directories(root: &Path, files: &[PathBuf]) -> Vec<String> {
    files
        .iter()
        .filter(|path| path.file_name().and_then(|name| name.to_str()) == Some("package.json"))
        .filter_map(|path| path.parent())
        .map(|dir| relative_slash_path(root, dir))
        .collect()
}

pub fn unmatched_patterns(patterns: &[String], package_dirs: &[String]) -> Result<Vec<String>> {
    let mut missing = Vec::new();
    for pattern in patterns {
        let (excluded, normalized) = split_workspace_pattern(pattern);
        if excluded {
            continue;
        }
        let matcher = WorkspaceGlob::compile(&normalized)?;
        if !package_dirs.iter().any(|dir| matcher.is_match(dir)) && !missing.contains(pattern) {
            missing.push(pattern.clone());
        }
    }
    missing.sort();
    Ok(missing)
}

pub fn covered_workspace_dirs(
    root: &Path,
    files: &[PathBuf],
    workspace_globs: &[String],
) -> Result<HashSet<String>> {
    let include = build_workspace_globset(workspace_globs, false)?;
    let exclude = build_workspace_globset(workspace_globs, true)?;
    Ok(files
        .iter()
        .filter(|path| path.file_name().and_then(|name| name.to_str()) == Some("package.json"))
        .filter_map(|path| path.parent())
        .filter_map(|dir| {
            let rel = relative_slash_path(root, dir);
            (include.is_match(rel.as_str()) && !exclude.is_match(rel.as_str())).then_some(rel)
        })
        .collect())
}

pub fn build_workspace_globset(patterns: &[String], excluded: bool) -> Result<WorkspaceGlobSet> {
    WorkspaceGlobSet::build(patterns, excluded)
}

pub fn package_root_matches(dir: &str, normalized_root: &str) -> bool {
    !dir.is_empty()
        && !normalized_root.is_empty()
        && (dir == normalized_root
            || dir
                .strip_prefix(normalized_root)
                .is_some_and(|rest| rest.starts_with('/')))
}

pub fn path_under_package_roots(path: &str, package_roots: &[String]) -> bool {
    package_roots
        .iter()
        .any(|root| package_root_matches(path, &normalize_relative_path(root)))
}

pub fn unmatched_package_roots(package_roots: &[String], package_dirs: &[String]) -> Vec<String> {
    let mut missing = Vec::new();
    for configured in package_roots {
        let normalized = normalize_relative_path(configured);
        let matched = package_dirs
            .iter()
            .any(|dir| package_root_matches(dir, &normalized));
        if !matched && !missing.contains(configured) {
            missing.push(configured.clone());
        }
    }
    missing.sort();
    missing
}

pub fn normalize_relative_path(path: &str) -> String {
    no_mistakes_rule_kernel::paths::normalize_glob(path)
}
