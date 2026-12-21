use super::json::package_json_has_jest_config;
use super::materialize::{
    inherit_root_options, materialize_project, resolve_effective_root_dir, MaterializeContext,
};
use super::{parse_config_with_visited, JestProjectEntry, JestRawOptions};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::relative_slash_path;
use crate::fx::PathSet;
use crate::integration_tests::project_config::ConfigProjectInput;
use crate::integration_tests::types::ConfigProject;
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

pub(super) fn resolve_project_entries(
    input: &ConfigProjectInput<'_>,
    root_options: &JestRawOptions,
    entries: &[JestProjectEntry],
    visible_files: Option<&PathSet>,
    visited: &mut BTreeSet<PathBuf>,
) -> Result<Vec<ConfigProject>> {
    let parent_root_dir =
        resolve_effective_root_dir(input.config_dir, root_options.root_dir.as_deref());
    let mut projects = Vec::new();
    for entry in entries {
        match entry {
            JestProjectEntry::Inline(child) => {
                let mut merged = (**child).clone();
                inherit_root_options(&mut merged, root_options, input.path, &parent_root_dir);
                projects.push(materialize_project(
                    MaterializeContext {
                        root: input.root,
                        raw_config: input.raw,
                        config_dir: &parent_root_dir,
                        visible_files,
                        resolver: input.resolver,
                    },
                    merged,
                )?);
            }
            JestProjectEntry::Path(raw_entry) => {
                let matched_configs = resolve_project_path_configs(
                    input.root,
                    &parent_root_dir,
                    raw_entry,
                    visible_files,
                )?;
                anyhow::ensure!(
                    !matched_configs.is_empty(),
                    "Jest project entry `{raw_entry}` in {} matched no config file",
                    input.path.display()
                );
                for config_path in matched_configs {
                    let source =
                        crate::integration_tests::runner_config::read_request_source(&config_path)
                            .with_context(|| {
                                format!(
                                    "Jest project config does not exist: {}",
                                    config_path.display()
                                )
                            })?;
                    let child_raw = relative_slash_path(input.root, &config_path);
                    let child_input = ConfigProjectInput {
                        root: input.root,
                        framework: input.framework,
                        raw: &child_raw,
                        path: &config_path,
                        source: &source,
                        config_dir: config_path.parent().unwrap_or(input.root),
                        resolver: input.resolver,
                    };
                    projects.append(&mut parse_config_with_visited(
                        &child_input,
                        visible_files,
                        visited,
                        Some((root_options, input.path, &parent_root_dir)),
                    )?);
                }
            }
            JestProjectEntry::Dynamic { line } => {
                crate::integration_tests::runner_config::record_unresolved_vitest_projects(
                    input.path, *line,
                );
            }
        }
    }
    Ok(projects)
}

fn resolve_project_path_configs(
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
        if file
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| JEST_CONFIG_CANDIDATES.contains(&name))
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
        (visible.contains(&path) && has_project_config(&path)).then_some(path)
    })
}

fn has_project_config(path: &Path) -> bool {
    !path.ends_with("package.json")
        || crate::integration_tests::runner_config::read_request_source(path)
            .is_ok_and(|source| package_json_has_jest_config(&source))
}
