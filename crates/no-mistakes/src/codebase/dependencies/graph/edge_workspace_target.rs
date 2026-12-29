// Keep the runtime entry on the classification for initialization analysis.
// Workspace graph edges use the independent TypeScript package projection once
// it ran; a paths mapping still suppresses the duplicate package edge.
fn workspace_edge_target<'a>(
    found: &'a crate::codebase::ts_resolver::ImportClassification,
    resolver: &dyn ImportResolution,
    specifier: &str,
    importer: &Path,
    retain_runtime: bool,
    visible: impl FnOnce(&Path) -> bool,
) -> Option<&'a Path> {
    if found.typescript_workspace_checked() {
        return if retain_runtime {
            found.workspace_path()
        } else {
            found.resolver_path()
        };
    }
    let entry = found.workspace_path()?;
    if found.resolver_path().is_some_and(|local| {
        local != entry && resolver.matches_paths_alias(specifier, importer) && visible(local)
    }) {
        return None;
    }
    Some(entry)
}
