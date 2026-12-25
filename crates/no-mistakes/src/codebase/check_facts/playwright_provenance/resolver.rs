use super::{CheckFactPlan, FactRequest, Path, PathSet, SourceStore};
use crate::codebase::ts_resolver::{
    ImportResolution, ScopedImportResolver, TsConfigCatalog, WorkspaceFallbackResolver,
};

/// Lends the request's import resolver and the files it may resolve to.
pub(super) fn with(
    session: FactRequest<'_>,
    root: &Path,
    sources: &SourceStore,
    plan: &CheckFactPlan,
    run: impl FnOnce(&dyn ImportResolution, &PathSet),
) {
    let visible = sources
        .inventory()
        .paths()
        .iter()
        .cloned()
        .collect::<PathSet>();
    let workspace = crate::codebase::check_facts::workspace_setup::workspace_for(
        session.session,
        root,
        sources,
    );
    let fallback;
    let catalog = match plan.query_annotation_catalog.as_deref() {
        Some(catalog) => catalog,
        None => {
            fallback = TsConfigCatalog::from_visible_and_sources_with_workspace(
                root,
                &[root.to_path_buf()],
                &sources.inventory().paths(),
                sources,
                &workspace,
            );
            &fallback
        }
    };
    let scoped = ScopedImportResolver::new_in_session(catalog, &visible, session.session);
    let resolver = WorkspaceFallbackResolver::new(&scoped, &workspace, &visible);
    run(&resolver, &visible);
}
