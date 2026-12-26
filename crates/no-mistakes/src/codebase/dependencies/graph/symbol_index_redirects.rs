// These forms can name a file without introducing a local binding.
fn file_import(import: &ExtractedImport) -> bool {
    !import.computed
        && (matches!(import.kind, ImportKind::Require | ImportKind::Dynamic)
            || (import.kind == ImportKind::Type && !import.re_export)
            || (import.kind == ImportKind::Static && import.side_effect_only))
}

fn created_require_file_import<'a>(
    key: &str,
    path: &Path,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    graph_files: &'a GraphFiles,
) -> Option<&'a Path> {
    let resolved =
        workspace.resolve_created_require_redirect_from_file_visible(key, path, graph_files)?;
    graph_files.visible_path(&resolved)
}
