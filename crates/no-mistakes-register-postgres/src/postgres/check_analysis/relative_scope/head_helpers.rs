//! Low annotation imports reuse the scoped request resolver and prepared file map.
use super::CheckFileFacts;
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::ts_resolver::ScopedImportResolver;
use no_mistakes_core::codebase::ts_source::FileIdMap;
use no_mistakes_core::codebase::workspace_resolution::IndexedWorkspaceMap;
use no_mistakes_core::codebase::{
    ts_resolver::ImportResolution, workspace_resolution::WorkspaceLoadKind,
};
use no_mistakes_core::fx::PathSet;

pub(super) fn has_candidates(files: &FileIdMap<CheckFileFacts>) -> bool {
    files.values().any(|file| {
        file.postgres()
            .query_annotation_heads
            .as_ref()
            .is_some_and(|heads| heads.has_pending_imports())
    })
}

pub(super) fn project(
    files: &mut FileIdMap<CheckFileFacts>,
    resolver: &ScopedImportResolver<'_>,
    workspace: &IndexedWorkspaceMap,
    visible: &PathSet,
) {
    crate::postgres::query_annotation::heads::project(files, |specifier, from| {
        if let Some(target) = resolver.resolve(specifier, from) {
            return visible.contains(&target).then_some(target);
        }
        resolver.workspace_target(
            workspace,
            specifier,
            from,
            visible,
            WorkspaceLoadKind::Import,
        )
    });
}
