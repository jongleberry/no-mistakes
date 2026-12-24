use crate::codebase::ts_resolver::ImportResolverFacade;
use crate::codebase::workspace_resolution::WorkspaceMap;
use std::path::{Path, PathBuf};

pub(super) fn resolve_export_source<R: ImportResolverFacade>(
    source: &str,
    importing_file: &Path,
    resolver: &R,
    workspace: &WorkspaceMap,
    remapper: &crate::codebase::ts_source::FrozenPathRemapper,
    load: crate::codebase::workspace_resolution::WorkspaceLoadKind,
) -> Option<PathBuf> {
    if let Some(path) = resolver.resolve(source, importing_file) {
        return remapper.remap(&path);
    }
    let workspace_path = workspace.resolve_from_with_conditions(
        source,
        importing_file,
        resolver.visible_files(),
        load,
        resolver.custom_conditions(importing_file),
    );
    workspace_path.and_then(|path| remapper.remap(&path))
}
