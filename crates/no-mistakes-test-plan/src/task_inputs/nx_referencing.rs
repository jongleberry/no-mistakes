//! The project whose target is referenced, and how Nx reads the workspace around it.

use super::nx_index::NxProjects;
use super::nx_projects::{self, NxNode};
use super::TaskInputView;
use serde_json::Value;
use std::collections::BTreeMap;

/// The project whose target is referenced, and the configuration it was found in.
pub(super) struct Referencing<'a> {
    pub(super) nx_json: &'a Value,
    pub(super) workspace_inputs: &'a BTreeMap<String, Vec<Value>>,
    pub(super) project_file: Option<&'a str>,
    pub(super) project_root: &'a str,
    /// The task input sets `projectRoot`.
    pub(super) explicit_root: bool,
    pub(super) nx_file: &'a str,
    /// The file that declares the target's inputs, for messages.
    pub(super) file: &'a str,
}

/// The configuration named by `project` is the project; otherwise the one at `projectRoot`.
/// With neither, no project is named, and the repository root's is not assumed.
pub(super) fn referencing_node(
    view: &TaskInputView<'_>,
    projects: &NxProjects,
    from: &Referencing<'_>,
) -> Option<NxNode> {
    let file = from
        .project_file
        .filter(|file| !file.ends_with("package.json"));
    let Some(file) = file else {
        if from.project_file.is_none() && !from.explicit_root {
            return None;
        }
        let index = projects.at_root(from.project_root)?;
        return Some(projects.nodes[index].clone());
    };
    let manifest = match from.project_root {
        "" => "package.json".to_string(),
        root => format!("{root}/package.json"),
    };
    let manifest = view.visible_files().contains(&manifest).then_some(manifest);
    let file = Some(file.to_string());
    Some(nx_projects::read(view, from.project_root, file, manifest))
}

/// Whether Nx reads imports to add dependencies: `analyzeSourceFiles`, or by default when the
/// root manifest installs one of its JavaScript plugins.
pub(super) fn analyzes_sources(view: &TaskInputView<'_>, nx_json: &Value) -> bool {
    let plugins = nx_json.get("pluginsConfig");
    if let Some(config) = plugins.and_then(|all| all.get("@nx/js").or_else(|| all.get("@nrwl/js")))
    {
        return config.get("analyzeSourceFiles") != Some(&Value::Bool(false));
    }
    let Ok(manifest) = view.manifest("package.json") else {
        return false;
    };
    ["dependencies", "devDependencies"]
        .iter()
        .filter_map(|field| manifest.get(field).and_then(Value::as_object))
        .flat_map(serde_json::Map::keys)
        .filter_map(|name| {
            name.strip_prefix("@nx/")
                .or_else(|| name.strip_prefix("@nrwl/"))
        })
        .any(|name| ["workspace", "js", "node", "next", "react", "angular", "web"].contains(&name))
}
