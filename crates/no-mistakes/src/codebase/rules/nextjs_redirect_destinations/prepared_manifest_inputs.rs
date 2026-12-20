use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{JsonLoadError, SourceStore};
use crate::codebase::workspaces::IndexedWorkspaceMap;
use crate::config::v2::NoMistakesConfig;
use std::collections::BTreeMap;
use std::io::ErrorKind;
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
/// metadata for nested request roots and configured sibling projects. The
/// overlay does not widen ordinary workspace package selection.
#[doc(hidden)]
pub fn manifest_inputs(
    root: &Path,
    config: &NoMistakesConfig,
    workspace: Arc<IndexedWorkspaceMap>,
    sources: &SourceStore,
    paths: impl Fn(&Path) -> Arc<Vec<PathBuf>>,
) -> (Arc<Vec<PathBuf>>, Arc<IndexedWorkspaceMap>) {
    if !super::super::postgres_sql_statement_policy::needs_manifest_imports(config) {
        return (paths(root), workspace);
    }
    let projects = external_manifest_projects(root, config);
    let visible = visible_paths_for_projects(root, &projects, &paths);
    let overlay = package_type_overlay(root, &projects, sources, &visible);
    if overlay.is_empty() {
        return (visible, workspace);
    }
    (
        visible,
        Arc::new(workspace.as_ref().with_package_type_overlay(overlay)),
    )
}

fn external_manifest_projects(root: &Path, config: &NoMistakesConfig) -> Vec<PathBuf> {
    let root = normalize_path(root);
    super::super::postgres_sql_statement_policy::manifest_project_roots(&root, config)
        .into_iter()
        .filter(|project| !project.starts_with(&root))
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
    root: &Path,
    projects: &[PathBuf],
    sources: &SourceStore,
    visible: &[PathBuf],
) -> BTreeMap<PathBuf, Option<String>> {
    let normalized_root = normalize_path(root);
    let mut package_types = BTreeMap::new();
    let mut root_has_manifest = false;
    for manifest in visible
        .iter()
        .filter(|path| path.file_name().and_then(|name| name.to_str()) == Some("package.json"))
    {
        let Some(directory) = manifest.parent().map(normalize_path) else {
            continue;
        };
        if directory == normalized_root {
            root_has_manifest = true;
        }
        if projects.iter().any(|project| directory.starts_with(project)) {
            package_types.insert(directory, read_package_type(manifest, sources));
        }
    }
    if !root_has_manifest {
        insert_ancestor_package_type(&mut package_types, &normalized_root, sources);
    }
    for project in projects {
        if !package_types.contains_key(project) {
            insert_ancestor_package_type(&mut package_types, project, sources);
        }
    }
    package_types
}

fn read_package_type(manifest: &Path, sources: &SourceStore) -> Option<String> {
    sources
        .parse_json_path(manifest)
        .ok()
        .and_then(|value| package_type_from_value(&value))
}

fn package_type_from_value(value: &serde_json::Value) -> Option<String> {
    value
        .get("type")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

fn insert_ancestor_package_type(
    package_types: &mut BTreeMap<PathBuf, Option<String>>,
    start: &Path,
    sources: &SourceStore,
) {
    if let Some((directory, package_type)) = nearest_ancestor_package_type(start, sources) {
        package_types.entry(directory).or_insert(package_type);
    }
}

fn nearest_ancestor_package_type(
    start: &Path,
    sources: &SourceStore,
) -> Option<(PathBuf, Option<String>)> {
    for directory in start.ancestors().skip(1) {
        if directory.file_name().is_some_and(|name| name == "node_modules") {
            break;
        }
        match sources.parse_json_path(&directory.join("package.json")) {
            Ok(value) => {
                return Some((normalize_path(directory), package_type_from_value(&value)));
            }
            Err(JsonLoadError::Io(error)) if error.kind() == ErrorKind::NotFound => {}
            Err(_) => {
                return Some((normalize_path(directory), None));
            }
        }
    }
    None
}

#[cfg(test)]
#[path = "prepared_manifest_inputs_tests.rs"]
mod tests;
