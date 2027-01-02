use super::model::{AngularWorkspace, UnreadableKind, UnreadableManifest};
use super::parse::{mentions_angular_executor, parse_jsonc, project_from_value};
use crate::codebase::ts_source::SourceStore;
use crate::fx::PathSet;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Read every `angular.json` and Angular-executor `project.json` in an
/// inventory the caller already has. Nothing is read when the inventory has no
/// such manifest, so repositories without Angular pay one name comparison per
/// file. Comments and trailing commas are accepted, as Angular accepts them.
pub(crate) fn load<'a>(
    root: &Path,
    files: impl IntoIterator<Item = &'a PathBuf>,
    sources: &SourceStore,
) -> AngularWorkspace {
    let mut manifests: Vec<&PathBuf> = Vec::new();
    let mut anchors = PathSet::default();
    for path in files {
        match path.file_name().and_then(|name| name.to_str()) {
            Some("angular.json") => {
                anchors.insert(path.clone());
                manifests.push(path);
            }
            Some("project.json") => manifests.push(path),
            Some("nx.json") => {
                anchors.insert(path.clone());
            }
            _ => {}
        }
    }
    let mut workspace = AngularWorkspace::default();
    manifests.sort();
    manifests.dedup();
    for manifest in manifests {
        let is_angular_json = manifest.ends_with("angular.json");
        let Some(value) = read_manifest(manifest, !is_angular_json, sources, &mut workspace) else {
            continue;
        };
        let Some(dir) = manifest.parent() else {
            continue;
        };
        if is_angular_json {
            let projects = value.get("projects").and_then(Value::as_object);
            for (name, project) in projects.into_iter().flatten() {
                let project_root = project.get("root").and_then(Value::as_str).unwrap_or("");
                workspace.projects.push(project_from_value(
                    name,
                    project,
                    dir,
                    Path::new(project_root),
                ));
            }
        } else {
            let base = nx_workspace_root(root, manifest, &anchors);
            let name = value
                .get("name")
                .and_then(Value::as_str)
                .or_else(|| dir.file_name().and_then(|name| name.to_str()))
                .unwrap_or("");
            let project_root = value.get("root").and_then(Value::as_str);
            let project_root = project_root.map_or_else(|| dir.to_path_buf(), PathBuf::from);
            workspace
                .projects
                .push(project_from_value(name, &value, base, &project_root));
        }
    }
    workspace
}

fn read_manifest(
    manifest: &Path,
    only_if_angular: bool,
    sources: &SourceStore,
    workspace: &mut AngularWorkspace,
) -> Option<Value> {
    let mut unreadable = |kind, message: String| {
        workspace.unreadable.push(UnreadableManifest {
            manifest: manifest.to_path_buf(),
            kind,
            message,
        });
    };
    let source = match sources.read_source_path(manifest) {
        Ok(source) => source,
        // An unreadable `project.json` cannot be checked for its executor, so
        // it stays possibly Angular, scoped to its folder.
        Err(err) => {
            unreadable(UnreadableKind::Read, err.to_string());
            return None;
        }
    };
    if only_if_angular && !mentions_angular_executor(&source) {
        return None;
    }
    match parse_jsonc(&source) {
        Ok(value) => Some(value),
        Err(err) => {
            unreadable(
                UnreadableKind::Parse,
                format!("invalid Angular manifest JSON: {err}"),
            );
            None
        }
    }
}

fn nx_workspace_root<'a>(repo_root: &'a Path, manifest: &'a Path, anchors: &PathSet) -> &'a Path {
    manifest
        .ancestors()
        .skip(1)
        .take_while(|p| p.starts_with(repo_root))
        .find(|p| anchors.contains(&p.join("nx.json")) || anchors.contains(&p.join("angular.json")))
        .unwrap_or(repo_root)
}
