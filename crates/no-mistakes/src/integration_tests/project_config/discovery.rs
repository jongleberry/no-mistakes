use super::Framework;
use crate::config::v2::schema::StringOrList;
use std::path::{Path, PathBuf};

#[doc(hidden)]
pub fn resolve_config_path(root: &Path, raw: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &no_mistakes_invocation::RepoPath::resolve_os_path(root, raw),
    )
}

/// Only project patterns and setup dependencies move with the runner. Keep
/// the config path itself for imports and expressions based on __dirname.
pub(crate) fn project_base<'a>(
    root: &'a Path,
    framework: Framework,
    path: &'a Path,
    vitest_directories: &std::collections::BTreeMap<String, String>,
) -> std::borrow::Cow<'a, Path> {
    use no_mistakes_invocation::RepoPath;
    use std::borrow::Cow;
    if framework == Framework::Vitest && !vitest_directories.is_empty() {
        let key = RepoPath::relative_os_display(root, path);
        if let Some(dir) = vitest_directories.get(&key) {
            return Cow::Owned(RepoPath::resolve_os_path(root, dir));
        }
    }
    Cow::Borrowed(path.parent().unwrap_or(root))
}

#[doc(hidden)]
pub fn config_values_from_visible(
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
    let candidates = config_names(framework)
        .iter()
        .map(|name| resolve_config_path(root, name));
    let visible = crate::codebase::ts_resolver::visible_candidates(candidates, visible_paths);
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
