use crate::codebase::ts_source::relative_slash_path;
use no_mistakes_rules_tsconfig_gate::ProjectSourceInputs;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::application::tracked_tsconfigs;

#[doc(hidden)]
pub fn prepare_project_source_inputs(
    root: &Path,
    tracked_paths: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
) -> ProjectSourceInputs {
    let tracked = tracked_tsconfigs(root, tracked_paths);
    let config_paths = tracked
        .iter()
        .map(|path| crate::config::resolve(root, Path::new(path)))
        .collect::<Vec<_>>();
    let membership = crate::codebase::ts_resolver::TsConfigCatalog::project_source_membership(
        root,
        &config_paths,
        tracked_paths,
        sources,
        workspace,
    );
    tracked
        .into_iter()
        .map(|config| {
            let absolute = crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(root, Path::new(&config)));
            let mut inputs = membership
                .get(&absolute)
                .into_iter()
                .flat_map(|paths| paths.iter())
                .map(|path| relative_slash_path(root, path))
                .collect::<BTreeSet<_>>();
            if inputs.is_empty() {
                inputs.insert(config.clone());
            }
            (config, inputs)
        })
        .collect()
}
