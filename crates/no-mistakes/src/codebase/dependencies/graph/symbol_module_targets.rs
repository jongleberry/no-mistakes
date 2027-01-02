/// The files a module read loads and the edge kind that reaches it. A package
/// name that resolves inside the workspace is a workspace import.
pub(crate) fn resolve_module_reads(
    (specifier, kind): (&str, ImportKind),
    importer: &Path,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    visible: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
) -> [Option<(PathBuf, EdgeKind)>; 2] {
    resolve_module_reads_with_roles((specifier, kind), importer, resolver, workspace, visible, false)
}

/// Only role-reporting symbol traversals follow local compiler siblings.
fn resolve_module_reads_with_roles(
    (specifier, kind): (&str, ImportKind),
    importer: &Path,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    visible: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
    report: bool,
) -> [Option<(PathBuf, EdgeKind)>; 2] {
    let found = resolver.classify_import(specifier, importer, workspace, visible, kind);
    let package = !specifier.starts_with('.') && found.workspace_path().is_some();
    let edge = match (kind, package) {
        (ImportKind::Type, false) => EdgeKind::TypeImport,
        (ImportKind::Type, true) => EdgeKind::WorkspaceTypeImport,
        (_, true) => EdgeKind::WorkspaceImport,
        (ImportKind::Dynamic, false) => EdgeKind::DynamicImport,
        (ImportKind::Static, false) => EdgeKind::Import,
        (ImportKind::Require | ImportKind::RequireResolve, false) => EdgeKind::Require,
    };
    let sibling = report.then(|| found.local_compiler_sibling(specifier, kind, visible)).flatten();
    [
        found.typescript_preferred_path(),
        additional_workspace_runtime(&found, workspace, specifier, kind).or(sibling.as_deref()),
    ]
    .map(|path| path.map(|file| (file.to_path_buf(), edge)))
}

/// Resolves a specifier to a file and the edge kind that reaches it.
type ResolveRead<'a, 'b> = dyn Fn(&str, ImportKind) -> [Option<(&'b Path, EdgeKind)>; 2] + 'a;
