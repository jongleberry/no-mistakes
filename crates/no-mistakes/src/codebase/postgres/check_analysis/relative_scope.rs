use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{workspace_setup as setup, CheckFileFacts};
use crate::codebase::ts_resolver::{ImportResolver, ScopedImportResolver, TsConfigCatalog};
use crate::codebase::ts_source::{FileIdMap, SourceStore};
use crate::codebase::{ts_resolver::ImportResolution, workspace_resolution::WorkspaceLoadKind};
use crate::fx::PathSet;
use std::path::Path;

mod caller_alias;
mod declared_modules;
mod export_trust;
mod head_helpers;
mod imported_literals;
mod imported_sql;
mod package_roots;
use package_roots::project_packages;
use setup::{tsconfig_for, workspace_for};
mod typed;
mod unproven;
pub(crate) use unproven::unproven_sites;
pub(crate) fn count_unproven_in_view(files: &FileIdMap<std::sync::Arc<CheckFileFacts>>) -> u32 {
    unproven::count_unproven_member_queries(files.values().map(std::sync::Arc::as_ref))
}

/// Promote relative scoped-executor candidates using the request resolver cache.
///
/// Files with no candidates are not promoted. A missing package root drops them.
/// Every file's declared receiver types are released before this returns.
pub(crate) fn project_relative_executor_scopes(
    session: &AnalysisSession,
    root: &Path,
    sources: &SourceStore,
    catalog: Option<&TsConfigCatalog>,
    files: &mut FileIdMap<CheckFileFacts>,
    support: crate::codebase::postgres_analysis::LiteralSupport<'_>,
) -> u32 {
    let aliases = files
        .into_iter()
        .any(|(_, f)| !f.postgres().caller_alias.violations.is_empty());
    let typed = typed::needed(files);
    let low_helpers = files.into_iter().any(|(_, file)| {
        !file
            .postgres()
            .sql_identifier_syntax
            .recovery
            .calls
            .is_empty()
    });
    let annotation = files
        .into_iter()
        .any(|(_, file)| !file.postgres().query_annotation.is_empty());
    let head_helpers = head_helpers::has_candidates(files);
    let exports = imported_literals::has_candidates(files) || export_trust::has_candidates(files);
    let imported = imported_sql::has_candidates(files);
    let needs_scoped =
        aliases || typed || exports || imported || annotation || low_helpers || head_helpers;
    if !needs_scoped && !has_relative_candidates(files) {
        return finish_projection(files);
    }
    let tsconfig = tsconfig_for(session, root, sources);
    let workspace = workspace_for(session, root, sources);
    let mut visible = PathSet::default();
    for path in sources.inventory().paths().iter() {
        visible.insert(path.clone());
    }
    let resolver = ImportResolver::new_in_session(tsconfig.as_ref(), Some(&visible), session);
    let fallback;
    let scoped = if needs_scoped {
        // Preserve forced configs. Only compatibility collectors need a catalog
        // built from the existing inventory for per-importer resolution.
        let catalog = match catalog {
            Some(catalog) => catalog,
            None => {
                fallback = TsConfigCatalog::from_visible_and_sources_with_workspace(
                    root,
                    &[root.to_path_buf()],
                    sources.inventory().paths().as_ref(),
                    sources,
                    &workspace,
                );
                &fallback
            }
        };
        Some(ScopedImportResolver::new_in_session(
            catalog, &visible, session,
        ))
    } else {
        None
    };
    if let Some(scoped) = &scoped {
        // Before the other projections read this file's pending work.
        if exports {
            imported_literals::project(files, sources, support, |specifier, from| {
                resolve_scoped_workspace(scoped, &workspace, &visible, specifier, from)
            });
        }
        let declarations = typed::Declarations {
            session,
            root,
            sources,
            catalog,
            tsconfig: &tsconfig,
            resolver: &resolver,
        };
        typed::project(files, &workspace, &declarations, |specifier, from| {
            resolve_scoped_workspace(scoped, &workspace, &visible, specifier, from)
        });
    }
    project_packages(files, sources, &workspace, &resolver);
    if let Some(resolver) = scoped {
        let resolve = |specifier: &str, from: &Path| {
            resolve_scoped_workspace(&resolver, &workspace, &visible, specifier, from)
        };
        if aliases {
            caller_alias::project(files, resolve);
        }
        if head_helpers {
            head_helpers::project(files, &resolver, &workspace, &visible);
        }
        if imported {
            imported_sql::project(files, resolve);
        }
        if low_helpers {
            crate::codebase::postgres::sql_identifier_syntax::helper_recovery::project(
                files,
                |specifier, from| {
                    if let Some(target) = resolver.resolve(specifier, from) {
                        return visible.contains(&target).then_some(target);
                    }
                    resolver.workspace_target(
                        &workspace,
                        specifier,
                        from,
                        &visible,
                        WorkspaceLoadKind::Import,
                    )
                },
            );
        }
        if annotation {
            crate::perf_trace::trace("postgres.annotation.project", || {
                crate::codebase::postgres::query_annotation::project::project(
                    files,
                    |specifier, from| {
                        // A symlink alias may be visible without an exact prepared
                        // source. Never replace that hit with a workspace target.
                        if let Some(target) = resolver.resolve(specifier, from) {
                            return visible.contains(&target).then_some(target);
                        }
                        resolver.workspace_target(
                            &workspace,
                            specifier,
                            from,
                            &visible,
                            WorkspaceLoadKind::Import,
                        )
                    },
                );
            });
        }
    }
    finish_projection(files)
}

fn resolve_scoped_workspace(
    resolver: &ScopedImportResolver<'_>,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    visible: &PathSet,
    specifier: &str,
    from: &Path,
) -> Option<std::path::PathBuf> {
    resolver.resolve(specifier, from).or_else(|| {
        resolver.workspace_target(
            workspace,
            specifier,
            from,
            visible,
            WorkspaceLoadKind::Import,
        )
    })
}

fn finish_projection(files: &mut FileIdMap<CheckFileFacts>) -> u32 {
    package_roots::release_receiver_types(files);
    let count = unproven::count_unproven_member_queries(files.values());
    unproven::note_unproven_member_queries(count);
    count
}

fn has_relative_candidates(files: &FileIdMap<CheckFileFacts>) -> bool {
    files.into_iter().any(|(_, facts)| {
        facts
            .postgres()
            .embedded_sql
            .iter()
            .any(|(_, embedded)| !embedded.pending_relative.candidates.is_empty())
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
