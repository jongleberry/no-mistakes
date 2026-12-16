/// Select only the target Node's loader selects. The compatibility reverse
/// projection has a fallback after an unmatched condition; created-require
/// package redirects must instead fail like Node.
pub fn exports_to_entry_path_strict_for_load(
    exports: &serde_json::Value,
    load: WorkspaceLoadKind,
) -> Option<String> {
    strict_entry_for_load(exports.get(".").unwrap_or(exports), load, false, None)
}

fn strict_entry_for_load(
    value: &serde_json::Value,
    load: WorkspaceLoadKind,
    internal: bool,
    capture: Option<&str>,
) -> Option<String> {
    match package_target(value, load, internal) {
        PackageTarget::Selected(path) => mapped_path(path, capture),
        PackageTarget::Unmatched | PackageTarget::Blocked | PackageTarget::Invalid => None,
    }
}

pub fn resolve_export_subpath_strict_for_load(
    exports: &serde_json::Value,
    subpath: &str,
    load: WorkspaceLoadKind,
) -> Option<String> {
    let (value, capture) = matching_subpath(exports, subpath)?;
    strict_entry_for_load(value, load, subpath.starts_with('#'), capture)
}
