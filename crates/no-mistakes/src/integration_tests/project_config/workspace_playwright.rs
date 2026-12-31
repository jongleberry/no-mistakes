use super::discovery::PLAYWRIGHT_CONFIGS;
use std::path::Path;

/// Nested Playwright configs a repository plan can aggregate when no root
/// config owns discovery. The filenames stay in `PLAYWRIGHT_CONFIGS`.
#[doc(hidden)]
pub(crate) fn workspace_playwright_configs(
    root: &Path,
    workspace: &crate::codebase::workspaces::WorkspaceMap,
    inventory: &crate::codebase::ts_source::FileInventory,
) -> Vec<String> {
    let configs = |dir: &Path| {
        PLAYWRIGHT_CONFIGS
            .iter()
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
        .filter_map(|package| configs(&package.dir).into_iter().next())
        .map(|path| crate::codebase::ts_source::relative_slash_path(root, &path))
        .collect::<Vec<_>>();
    paths.sort();
    paths
}
