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

fn loader_path(
    base: &crate::codebase::dependencies::extract::RequireBase,
    path: &Path,
) -> Option<PathBuf> {
    use crate::codebase::dependencies::extract::RequireBase;
    use url::Url;
    match base {
        RequireBase::Module => Some(path.to_owned()),
        RequireBase::RelativeUrl(value) => Url::from_file_path(path)
            .ok()?
            .join(value)
            .ok()?
            .to_file_path()
            .ok(),
        RequireBase::Literal(value) if Path::new(value).is_absolute() => Some(PathBuf::from(value)),
        RequireBase::Literal(value) => Url::parse(value).ok()?.to_file_path().ok(),
        RequireBase::Unknown => None,
    }
}
