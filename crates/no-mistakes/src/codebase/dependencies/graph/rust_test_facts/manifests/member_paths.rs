use super::{dep_entries, parse_ws_dep, Path, PathBuf};
// Cargo enrolls in-tree path dependencies even if they are absent from members.
// Resolve inherited specs relative to the workspace that declared them.
pub(in super::super::super) fn member_paths(
    root: &Path,
    workspace: &toml::Value,
    directory: &Path,
    manifest: &toml::Value,
) -> Vec<PathBuf> {
    dep_entries(manifest)
        .into_iter()
        .filter_map(|(alias, spec)| {
            if spec.get("workspace").and_then(toml::Value::as_bool) == Some(true) {
                let ws_key = spec
                    .get("package")
                    .and_then(toml::Value::as_str)
                    .unwrap_or(alias);
                let inherited = workspace.get("dependencies")?.get(ws_key)?;
                parse_ws_dep(root, inherited).path
            } else {
                parse_ws_dep(directory, spec).path
            }
        })
        .collect()
}
