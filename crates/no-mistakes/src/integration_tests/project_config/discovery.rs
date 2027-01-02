use super::Framework;
use crate::config::v2::schema::StringOrList;
use std::path::{Path, PathBuf};

#[doc(hidden)]
pub fn resolve_config_path(root: &Path, raw: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &no_mistakes_invocation::RepoPath::resolve_os_path(root, raw),
    )
}

/// Keep an explicit mapping even when it names the config's own folder:
/// its project strings still follow the runner root, including imported lists.
#[doc(hidden)]
pub fn mapped_directory(
    root: &Path,
    framework: Framework,
    path: &Path,
    vitest_directories: &std::collections::BTreeMap<String, String>,
) -> Option<PathBuf> {
    use no_mistakes_invocation::RepoPath;
    if framework != Framework::Vitest || vitest_directories.is_empty() {
        return None;
    }
    let key = RepoPath::relative_os_display(root, path);
    vitest_directories
        .get(&key)
        .map(|dir| RepoPath::resolve_os_path(root, dir))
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

pub(super) const PLAYWRIGHT_CONFIGS: &[&str] = &[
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

/// Vitest loads global options independently of workspace project discovery.
/// Its Vite fallback follows Vitest extension order, not Vite CLI order.
#[doc(hidden)]
pub fn vitest_root_config(root: &Path, visible: &crate::fx::PathSet) -> Option<String> {
    ["vitest", "vite"]
        .into_iter()
        .flat_map(|runner| {
            VITEST_CONFIGS.iter().filter_map(move |name| {
                name.strip_prefix("vitest.config.")
                    .map(|ext| format!("{runner}.config.{ext}"))
            })
        })
        .find(|name| visible.contains(&resolve_config_path(root, name)))
}

#[doc(hidden)]
pub fn discovered_config_paths(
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

/// A repository plan aggregates package runs only when no root project owns discovery.
pub fn workspace_vitest_configs(
    root: &Path,
    workspace: &crate::codebase::workspaces::WorkspaceMap,
    inventory: &crate::codebase::ts_source::FileInventory,
) -> Vec<String> {
    const VITE: &[&str] = &[
        "vite.config.ts",
        "vite.config.mts",
        "vite.config.cts",
        "vite.config.js",
        "vite.config.mjs",
        "vite.config.cjs",
    ];
    let configs = |dir: &Path| {
        VITEST_CONFIGS
            .iter()
            .chain(VITE)
            .map(|name| dir.join(name))
            .filter(|path| inventory.id_for_normalized_path(path).is_some())
            .collect::<Vec<_>>()
    };
    if !configs(root).is_empty() {
        return Vec::new();
    }
    let mut paths = workspace
        .packages
        .iter()
        .flat_map(|package| {
            // Include all project arrays as at the root. Keep the first
            // inferred config for tests only its custom patterns select.
            configs(&package.dir).into_iter().enumerate().filter_map(|(index, path)| {
                (index == 0 || crate::integration_tests::test_config::vitest::is_vitest_project_array_path(&path))
                    .then_some(path)
            })
        })
        .map(|path| crate::codebase::ts_source::relative_slash_path(root, &path))
        .collect::<Vec<_>>();
    paths.sort();
    paths
}
