use super::json::package_json_is_project;
use super::mapper::expand_root_dir_in_value;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::relative_slash_path;
use crate::fx::PathSet;
use crate::integration_tests::runner_config::record_unresolved_jest_config;
use anyhow::{Context, Result};
use globset::GlobBuilder;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const JEST_CONFIG_CANDIDATES: &[&str] = &[
    "jest.config.ts",
    "jest.config.mts",
    "jest.config.cts",
    "jest.config.js",
    "jest.config.mjs",
    "jest.config.cjs",
    "jest.config.json",
    "package.json",
];

/// The config files that one string entry of `projects` names.
pub(super) fn resolve_project_path_configs(
    root: &Path,
    parent_root_dir: &Path,
    raw_entry: &str,
    visible_files: Option<&PathSet>,
) -> Result<Vec<PathBuf>> {
    let expanded = expand_project_entry(parent_root_dir, raw_entry);
    let Some(visible) = visible_files else {
        return Ok(Vec::new());
    };
    if expanded.contains(['*', '?', '[', '{']) {
        return resolve_glob_project_configs(root, raw_entry, &expanded, visible);
    }
    let normalized = normalize_path(Path::new(&expanded));
    if visible.contains(&normalized) {
        return Ok(vec![normalized]);
    }
    Ok(find_config_in_dir(&normalized, visible)
        .into_iter()
        .collect())
}

fn resolve_glob_project_configs(
    root: &Path,
    raw_entry: &str,
    expanded: &str,
    visible: &PathSet,
) -> Result<Vec<PathBuf>> {
    let prefix = format!("{}/", super::mapper::slash_path(root));
    let rel_pattern = expanded
        .strip_prefix(&prefix)
        .unwrap_or(expanded)
        .trim_end_matches('/');
    let matcher = GlobBuilder::new(rel_pattern)
        .literal_separator(true)
        .build()
        .with_context(|| format!("invalid Jest projects glob `{raw_entry}`"))?
        .compile_matcher();
    let mut matched_dirs = BTreeSet::new();
    let mut out = Vec::new();
    for file in visible {
        if !raw_entry.ends_with('/')
            && matcher.is_match(relative_slash_path(root, file))
            && has_project_config(file)
        {
            out.push(file.clone());
        }
        collect_matching_ancestor_dirs(root, file, &matcher, &mut matched_dirs);
    }
    for dir in matched_dirs {
        out.extend(find_config_in_dir(&dir, visible));
    }
    out.sort();
    out.dedup();
    Ok(out)
}

fn collect_matching_ancestor_dirs(
    root: &Path,
    file: &Path,
    matcher: &globset::GlobMatcher,
    matched_dirs: &mut BTreeSet<PathBuf>,
) {
    let mut ancestor = file.parent();
    while let Some(dir) = ancestor.filter(|dir| dir.starts_with(root)) {
        if matcher.is_match(relative_slash_path(root, dir)) {
            matched_dirs.insert(dir.to_path_buf());
        }
        ancestor = dir.parent();
    }
}

fn expand_project_entry(parent_root_dir: &Path, raw: &str) -> String {
    let replaced = super::mapper::expand_root_dir_in_value(raw, parent_root_dir);
    if Path::new(&replaced).is_absolute() {
        return replaced;
    }
    format!(
        "{}/{}",
        super::mapper::slash_path(parent_root_dir),
        replaced.strip_prefix("./").unwrap_or(&replaced),
    )
}

fn find_config_in_dir(dir: &Path, visible: &PathSet) -> Option<PathBuf> {
    JEST_CONFIG_CANDIDATES.iter().find_map(|candidate| {
        let path = normalize_path(&dir.join(candidate));
        if !visible.contains(&path) {
            return None;
        }
        if !has_project_config(&path) {
            record_unresolved_jest_config(&path, 1);
            return None;
        }
        Some(path)
    })
}

fn has_project_config(path: &Path) -> bool {
    !path.ends_with("package.json")
        || crate::integration_tests::runner_config::read_request_source(path)
            .is_ok_and(|source| package_json_is_project(&source))
}

/// The folders that Jest searches. One above `root` is `root`, since only its files are known.
pub(super) fn resolve_roots(
    root: &Path,
    effective_root_dir: &Path,
    roots: Option<&[String]>,
) -> Vec<PathBuf> {
    let within = |dir: PathBuf| {
        if root.starts_with(&dir) {
            root.to_path_buf()
        } else {
            dir
        }
    };
    let Some(roots) = roots.filter(|roots| !roots.is_empty()) else {
        return vec![within(effective_root_dir.to_path_buf())];
    };
    roots
        .iter()
        .map(|entry| {
            let expanded = expand_root_dir_in_value(entry, effective_root_dir);
            let path = Path::new(&expanded);
            within(normalize_path(&effective_root_dir.join(path)))
        })
        .collect()
}
