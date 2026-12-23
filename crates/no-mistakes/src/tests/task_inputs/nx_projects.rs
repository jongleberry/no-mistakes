//! The Nx projects of a repository, read from `project.json` and `package.json` the way Nx
//! names and merges them.

use super::nx_manifest::{add_package_deps, add_package_tags};
use super::patterns::normalize_project_root;
use super::TaskInputView;
use no_mistakes_rule_kernel::workspace_glob::WorkspaceGlobSet;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Debug, Default, Clone)]
pub(super) struct NxNode {
    pub(super) root: String,
    /// The project's configuration file, for messages.
    pub(super) file: String,
    pub(super) name: String,
    pub(super) package_name: Option<String>,
    /// The manifest cannot be read, so which dependency names this project is unknown.
    pub(super) unnamed: bool,
    pub(super) tags: Vec<String>,
    /// `(name, specifier)` of every `package.json` dependency.
    pub(super) package_deps: Vec<(String, String)>,
    pub(super) implicit: Vec<String>,
    /// `None` is a named input that cannot be read.
    pub(super) named_inputs: BTreeMap<String, Option<Vec<Value>>>,
    /// Why the project's dependencies and inputs cannot be known.
    pub(super) problem: Option<String>,
    /// Why its dependencies or tags alone cannot be known.
    pub(super) bad_list: Option<String>,
}

/// Every project Nx would infer from the visible files: each `project.json`, and each
/// `package.json` beside one, in a workspace, or at the root with an `nx` key.
pub(super) fn discover(view: &TaskInputView<'_>) -> Vec<NxNode> {
    let (mut configs, mut manifests) = (BTreeSet::new(), BTreeSet::new());
    let mut lerna = false;
    for path in view.visible_files() {
        match path.rsplit_once('/').unwrap_or(("", path)) {
            (dir, "project.json") => {
                configs.insert(dir.to_string());
            }
            (dir, "package.json") => {
                manifests.insert(dir.to_string());
            }
            ("", "lerna.json") => lerna = true,
            _ => {}
        }
    }
    // `lerna.json` declares packages of its own, so any manifest may be one of them.
    let globs = view.workspace_globs().filter(|_| !lerna);
    let members = globs.as_ref().map(|globs| {
        let include = WorkspaceGlobSet::build_lossy(globs, false);
        (include, WorkspaceGlobSet::build_lossy(globs, true))
    });
    let is_member = |dir: &String| {
        if dir.is_empty() {
            view.manifest("package.json")
                .is_ok_and(|manifest| manifest.get("nx").is_some())
        } else {
            members.as_ref().is_none_or(|(include, exclude)| {
                let dir = Path::new(dir);
                include.is_match_path(dir) && !exclude.is_match_path(dir)
            })
        }
    };
    let roots: BTreeSet<&String> = configs
        .iter()
        .chain(manifests.iter().filter(|dir| is_member(dir)))
        .collect();
    roots
        .into_iter()
        .map(|dir| {
            let file = |name: &str| match dir.as_str() {
                "" => name.to_string(),
                dir => format!("{dir}/{name}"),
            };
            read(
                view,
                dir,
                configs.contains(dir).then(|| file("project.json")),
                manifests.contains(dir).then(|| file("package.json")),
            )
        })
        .collect()
}

/// One project from its two configuration files. `project.json` wins over `package.json`.
pub(super) fn read(
    view: &TaskInputView<'_>,
    dir: &str,
    config: Option<String>,
    manifest: Option<String>,
) -> NxNode {
    let mut node = NxNode {
        root: dir.to_string(),
        file: config
            .clone()
            .or_else(|| manifest.clone())
            .unwrap_or_default(),
        ..NxNode::default()
    };
    let mut name = None;
    if let Some(file) = manifest {
        match view.manifest(&file) {
            Ok(json) => {
                node.package_name = text(&json, "name");
                name = node.package_name.clone();
                add_package_deps(&mut node, &json);
                add_package_tags(&mut node, &json);
                if let Some(nx) = json.get("nx").and_then(Value::as_object) {
                    name = nx
                        .get("name")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                        .or(name);
                    add_config(&mut node, nx, &file);
                }
            }
            Err(message) => {
                node.unnamed = true;
                node.problem = Some(message);
            }
        }
    }
    if let Some(file) = config {
        match view.load_json_object(&file) {
            Ok(json) => {
                if let Some(root) = json.get("root").and_then(Value::as_str) {
                    node.root = normalize_project_root(Some(root));
                }
                name = text(&json, "name").or(name);
                if let Some(object) = json.as_object() {
                    add_config(&mut node, object, &file);
                }
            }
            Err(warning) => node.problem = Some(warning.message),
        }
    }
    node.name = name.unwrap_or_else(|| dir.rsplit('/').next().unwrap_or_default().to_lowercase());
    node
}

fn text(json: &Value, key: &str) -> Option<String> {
    json.get(key).and_then(Value::as_str).map(str::to_string)
}

/// The keys `project.json` and a manifest's `nx` object share.
fn add_config(node: &mut NxNode, config: &Map<String, Value>, file: &str) {
    for (key, target) in [
        ("tags", &mut node.tags),
        ("implicitDependencies", &mut node.implicit),
    ] {
        let Some(value) = config.get(key) else {
            continue;
        };
        match value.as_array() {
            Some(items) if items.iter().all(Value::is_string) => {
                target.extend(items.iter().filter_map(Value::as_str).map(str::to_string));
            }
            _ => node.bad_list = Some(format!("`{key}` in `{file}` is not a list of strings")),
        }
    }
    let Some(named) = config.get("namedInputs") else {
        return;
    };
    let Some(named) = named.as_object() else {
        node.problem = Some(format!("`namedInputs` in `{file}` is not an object"));
        return;
    };
    for (name, value) in named {
        node.named_inputs
            .insert(name.clone(), value.as_array().cloned());
    }
}
