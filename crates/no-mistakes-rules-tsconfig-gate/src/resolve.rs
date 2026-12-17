use std::collections::BTreeSet;

/// Resolve the directory form accepted by `tsc --project` only when the
/// request's tracked tsconfig inventory proves that interpretation. This keeps
/// static command parsing path-only while correctly handling directories such
/// as `app.json` that a filename-suffix heuristic would misclassify.
#[doc(hidden)]
pub fn resolve_gate_projects_against_tracked(
    gate_projects: &BTreeSet<String>,
    tracked: &BTreeSet<String>,
) -> BTreeSet<String> {
    gate_projects
        .iter()
        .map(|project| resolve_gate_project_against_tracked(project, tracked))
        .collect()
}

pub(crate) fn resolve_gate_project_against_tracked(
    project: &str,
    tracked: &BTreeSet<String>,
) -> String {
    if tracked.contains(project) {
        return project.to_string();
    }
    let directory_config = if project == "." {
        "tsconfig.json".to_string()
    } else {
        format!("{project}/tsconfig.json")
    };
    if tracked.contains(&directory_config) {
        directory_config
    } else {
        project.to_string()
    }
}
