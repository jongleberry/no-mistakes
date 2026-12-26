use super::discovery::{ConfigFile, Runner};
use crate::config::v2::{ConfigView, NoMistakesConfig};
use crate::integration_tests::{project_config, types::Framework};
use std::path::{Path, PathBuf};

/// The Jest configs that this rule reads, normalized. Empty when it selects no Jest test.
pub(crate) fn jest_config_paths(
    root: &Path,
    config: &NoMistakesConfig,
    visible: &[PathBuf],
) -> Vec<PathBuf> {
    if !super::SelectedRunners::for_config(config).includes(Runner::Jest) {
        return Vec::new();
    }
    super::discovery::runner_config_files_from_visible(
        root,
        ConfigView::new(config).jest_configs(),
        Runner::Jest,
        visible,
    )
    .into_iter()
    .map(|file| crate::codebase::ts_resolver::normalize_path(&file.path))
    .collect()
}

pub(super) fn config_files(
    root: &Path,
    config: &NoMistakesConfig,
    visible: &[PathBuf],
    prepared: bool,
) -> Vec<ConfigFile> {
    let selected = super::SelectedRunners::for_config(config);
    if !prepared {
        return super::discovery::config_files_from_visible(root, config, visible)
            .into_iter()
            .filter(|file| selected.includes(file.runner))
            .collect();
    }
    let mut files = jest_config_paths(root, config, visible)
        .into_iter()
        .map(|path| ConfigFile {
            path,
            runner: Runner::Jest,
        })
        .collect::<Vec<_>>();
    if prepared && super::needs_vitest_configs(config) {
        files.extend(
            project_config::config_values_from_visible(
                root,
                Framework::Vitest,
                config.tests.vitest.configs.as_ref(),
                visible,
            )
            .into_iter()
            .map(|raw| ConfigFile {
                path: project_config::resolve_config_path(root, &raw),
                runner: Runner::Vitest,
            }),
        );
    }
    files
}
