use super::RULE_ID;
use no_mistakes_rule_kernel::finding::RuleFinding;

use anyhow::Result;
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use no_mistakes_rule_kernel::paths::relative_slash_path;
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
        if pattern.starts_with('!') {
            continue;
        }
        let normalized = normalize_relative_path(pattern);
        let glob = GlobBuilder::new(&normalized)
            .literal_separator(true)
            .build()?;
        let matcher = glob.compile_matcher();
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

pub fn build_workspace_globset(patterns: &[String], excluded: bool) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        let pattern = if excluded {
            let Some(stripped) = pattern.strip_prefix('!') else {
                continue;
            };
            stripped
        } else if pattern.starts_with('!') {
            continue;
        } else {
            pattern.as_str()
        };
        builder.add(
            GlobBuilder::new(&normalize_relative_path(pattern))
                .literal_separator(true)
                .build()?,
        );
    }
    Ok(builder.build()?)
}

pub fn path_under_package_roots(path: &str, package_roots: &[String]) -> bool {
    package_roots.iter().any(|root| {
        let root = normalize_relative_path(root);
        !root.is_empty() && (path == root || path.starts_with(&format!("{root}/")))
    })
}

pub fn normalize_relative_path(path: &str) -> String {
    no_mistakes_rule_kernel::paths::normalize_glob(path)
}
