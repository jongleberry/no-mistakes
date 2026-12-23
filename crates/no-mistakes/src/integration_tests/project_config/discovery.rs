use super::Framework;
use crate::config::v2::schema::StringOrList;
use std::path::{Path, PathBuf};

pub(crate) fn resolve_config_path(root: &Path, raw: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &no_mistakes_invocation::RepoPath::resolve_os_path(root, raw),
    )
}

pub(crate) fn config_values_from_visible(
    root: &Path,
    framework: Framework,
    configs: Option<&StringOrList>,
    visible: &[PathBuf],
) -> Vec<String> {
    configs.map_or_else(
        || discovered_config_paths(root, framework, visible),
        |configs| {
            super::globs::expand_explicit_config_values(
                root,
                &configs.values(),
                &visible.iter().cloned().collect(),
            )
        },
    )
}

const PLAYWRIGHT_CONFIGS: &[&str] = &[
    "playwright.config.ts",
    "playwright.config.mts",
    "playwright.config.cts",
    "playwright.config.js",
    "playwright.config.mjs",
    "playwright.config.cjs",
];
const VITEST_CONFIGS: &[&str] = &[
    "vitest.config.ts",
    "vitest.config.mts",
    "vitest.config.cts",
    "vitest.config.js",
    "vitest.config.mjs",
    "vitest.config.cjs",
    "vitest.workspace.ts",
    "vitest.workspace.mts",
    "vitest.workspace.cts",
    "vitest.workspace.js",
    "vitest.workspace.mjs",
    "vitest.workspace.cjs",
    "vitest.workspace.json",
    "vitest.projects.ts",
    "vitest.projects.mts",
    "vitest.projects.cts",
    "vitest.projects.js",
    "vitest.projects.mjs",
    "vitest.projects.cjs",
    "vitest.projects.json",
];

pub(crate) fn discovered_config_paths(
    root: &Path,
    framework: Framework,
    visible_paths: &[PathBuf],
) -> Vec<String> {
    // Normalize each path once, not once for every name.
    let mut candidates: crate::fx::PathSet = config_names(framework)
        .iter()
        .map(|name| resolve_config_path(root, name))
        .collect();
    let known = candidates.len();
    let mut visible = crate::fx::PathSet::default();
    for path in visible_paths {
        if visible.len() == known {
            break;
        }
        let path = crate::codebase::ts_resolver::normalize_path(path);
        visible.extend(candidates.take(&path));
    }
    discovered_configs(root, framework, &visible)
}

pub(super) fn discovered_configs(
    root: &Path,
    framework: Framework,
    visible: &crate::fx::PathSet,
) -> Vec<String> {
    let mut paths = config_names(framework)
        .iter()
        .filter(|name| visible.contains(&resolve_config_path(root, name)))
        .map(|name| (*name).to_string())
        .collect::<Vec<_>>();
    if framework == Framework::Vitest && paths.iter().any(|path| is_project_array(path)) {
        paths.retain(|path| is_project_array(path));
    }
    paths
}

fn config_names(framework: Framework) -> &'static [&'static str] {
    match framework {
        Framework::Playwright => PLAYWRIGHT_CONFIGS,
        Framework::Vitest => VITEST_CONFIGS,
        _ => &[],
    }
}

fn is_project_array(path: &str) -> bool {
    path.starts_with("vitest.workspace.") || path.starts_with("vitest.projects.")
}
