//! What Nx takes from a project's `package.json` besides its `nx` object.

use super::nx_projects::NxNode;
use no_mistakes_core::codebase::package_deps::ALL_DEPENDENCY_FIELDS;
use serde_json::Value;

pub(super) fn add_package_deps(node: &mut NxNode, manifest: &Value) {
    // A name with a specifier that is not a string still names its project here.
    for field in ALL_DEPENDENCY_FIELDS {
        for (name, spec) in manifest
            .get(*field)
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            let spec = spec.as_str().unwrap_or_default().to_string();
            node.package_deps.push((name.clone(), spec));
        }
    }
}

/// The tags Nx derives from a manifest.
pub(super) fn add_package_tags(node: &mut NxNode, manifest: &Value) {
    let private = manifest.get("private") == Some(&Value::Bool(true));
    let visibility = if private { "npm:private" } else { "npm:public" };
    node.tags.push(visibility.to_string());
    let keywords = manifest.get("keywords").and_then(Value::as_array);
    for keyword in keywords.into_iter().flatten().filter_map(Value::as_str) {
        node.tags.push(format!("npm:{keyword}"));
    }
}
