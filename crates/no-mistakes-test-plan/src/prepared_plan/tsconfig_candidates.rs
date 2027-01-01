use no_mistakes_core::codebase::workspaces::WorkspaceMap;
use no_mistakes_core::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};

pub(super) fn candidate_roots(
    root: &Path,
    workspace_map: &WorkspaceMap,
    config: &NoMistakesConfig,
    root_visible_paths: &[PathBuf],
) -> Vec<PathBuf> {
    let mut roots = Vec::with_capacity(workspace_map.packages.len() + 1);
    roots.push(root.to_path_buf());
    roots.extend(
        workspace_map
            .packages
            .iter()
            .map(|package| package.dir.clone()),
    );
    roots.extend(
        no_mistakes_core::integration_tests::configured_runner_config_dirs_from_visible(
            root,
            config,
            root_visible_paths,
        ),
    );
    roots
}
