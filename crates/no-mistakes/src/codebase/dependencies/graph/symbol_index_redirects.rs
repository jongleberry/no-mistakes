// Calls and side-effect imports have no named ESM binding. Only add file
// dependencies for redirects so unrelated reverse queries keep their scope.
fn file_redirect(import: &ExtractedImport) -> bool {
    let file_only = matches!(import.kind, ImportKind::Require | ImportKind::Dynamic)
        || (import.kind == ImportKind::Static && import.side_effect_only);
    file_only && !import.computed && import.specifier.starts_with('#')
}

fn redirected_file_import<'a>(
    key: &str,
    kind: ImportKind,
    path: &Path,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    resolver: &dyn ImportResolution,
    graph_files: &'a GraphFiles,
) -> Option<&'a Path> {
    let package = workspace.nearest_package(path)?;
    let load = crate::codebase::ts_resolver::workspace_import_kind(resolver, workspace, path, kind);
    if !package.redirects_to_package(key, load.into(), resolver.custom_conditions(path)) {
        return None;
    }
    let import_result = resolver.classify_import(key, path, workspace, graph_files, kind);
    graph_files.visible_path(import_result.preferred_path()?)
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
