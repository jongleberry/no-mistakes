use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use crate::codebase::workspaces::IndexedWorkspaceMap;
use crate::config::v2::NoMistakesConfig;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Complete manifest visibility: the request snapshot plus configured
/// sibling project snapshots outside the request root.
pub(crate) fn visible_paths(
    root: &Path,
    config: &NoMistakesConfig,
    paths: impl Fn(&Path) -> Arc<Vec<PathBuf>>,
) -> Arc<Vec<PathBuf>> {
    let projects = external_manifest_projects(root, config);
    visible_paths_for_projects(root, &projects, &paths)
}

/// Complete manifest inputs: visible paths plus nearest-package format
/// metadata for configured sibling projects. The overlay does not widen
/// ordinary workspace package selection.
#[doc(hidden)]
pub fn manifest_inputs(
    root: &Path,
    config: &NoMistakesConfig,
    workspace: Arc<IndexedWorkspaceMap>,
    sources: &SourceStore,
    paths: impl Fn(&Path) -> Arc<Vec<PathBuf>>,
) -> (Arc<Vec<PathBuf>>, Arc<IndexedWorkspaceMap>) {
    let projects = external_manifest_projects(root, config);
    let visible = visible_paths_for_projects(root, &projects, &paths);
    if projects.is_empty() {
        return (visible, workspace);
    }
    let overlay = package_type_overlay(&projects, sources, &visible);
    (
        visible,
        Arc::new(workspace.as_ref().with_package_type_overlay(overlay)),
    )
}

fn external_manifest_projects(root: &Path, config: &NoMistakesConfig) -> Vec<PathBuf> {
    super::super::postgres_sql_statement_policy::manifest_project_roots(root, config)
        .into_iter()
        .filter(|project| !project.starts_with(root))
        .collect()
}

fn visible_paths_for_projects(
    root: &Path,
    projects: &[PathBuf],
    paths: &impl Fn(&Path) -> Arc<Vec<PathBuf>>,
) -> Arc<Vec<PathBuf>> {
    let mut visible = paths(root);
    for project in projects {
        Arc::make_mut(&mut visible).extend(paths(project).iter().cloned());
    }
    visible
}

fn package_type_overlay(
    projects: &[PathBuf],
    sources: &SourceStore,
    visible: &[PathBuf],
) -> BTreeMap<PathBuf, Option<String>> {
    let mut package_types = BTreeMap::new();
    for manifest in visible.iter().filter(|path| {
        path.file_name().and_then(|name| name.to_str()) == Some("package.json")
            && projects.iter().any(|project| path.starts_with(project))
    }) {
        let Some(directory) = manifest.parent().map(normalize_path) else {
            continue;
        };
        let package_type = sources
            .parse_json_path(manifest)
            .ok()
            .and_then(|value| {
                value
                    .get("type")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned)
            });
        package_types.insert(directory, package_type);
    }
    package_types
}
