use super::super::{
    graph_edge_kind_for_extracted_import, module_references, resolved_import_edge_targets,
    workspace_edge_targets, Edge, EdgeKind, ExtractedImport, GraphEdgeBuildInputs, ImportKind,
    ImportResolution, ParsedImports,
};
use super::is_graphql_document;
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(super) fn extend_edge_seeds(
    pending: &mut Vec<(PathBuf, ())>,
    edges: &[Edge],
    include: impl Fn(EdgeKind) -> bool,
) {
    pending.extend(
        edges
            .iter()
            .filter(|(_, _, kind)| include(*kind))
            .filter_map(|(_, to, _)| to.as_file().filter(|path| is_graphql_document(path)))
            .map(|path| (path.to_owned(), ())),
    );
}

pub(super) fn missing_edge_seeds(
    inputs: &GraphEdgeBuildInputs<'_>,
    parsed_imports: &ParsedImports<'_>,
    workspace: &IndexedWorkspaceMap,
    resolver: &dyn ImportResolution,
) -> Vec<PathBuf> {
    let plan = inputs.plan;
    let check_workspace = !plan.workspace && workspace.has_resolvable_packages();
    parsed_imports
        .par_iter()
        .flat_map_iter(|(path, facts, reachable)| {
            module_references(facts)
                .filter(|imp| !matches!(imp.kind, ImportKind::Type | ImportKind::RequireResolve))
                .flat_map(move |imp| {
                    let Some(kind) = graph_edge_kind_for_extracted_import(imp, facts, reachable)
                    else {
                        return Vec::new();
                    };
                    let conditional = !plan.imports
                        && matches!(
                            kind,
                            EdgeKind::ConditionalRequire | EdgeKind::ConditionalDynamicImport
                        );
                    let package = check_workspace
                        && kind != EdgeKind::ConditionalRequire
                        && !imp.specifier.starts_with('.');
                    if !conditional && !package {
                        return Vec::new();
                    }
                    seed_targets_for_import(
                        (path, imp, kind),
                        (conditional, package),
                        inputs,
                        workspace,
                        resolver,
                    )
                })
        })
        .collect()
}

fn seed_targets_for_import(
    (path, imp, kind): (&Path, &ExtractedImport, EdgeKind),
    (conditional, package): (bool, bool),
    inputs: &GraphEdgeBuildInputs<'_>,
    workspace: &IndexedWorkspaceMap,
    resolver: &dyn ImportResolution,
) -> Vec<PathBuf> {
    let files = inputs.graph_files;
    let found = resolver.classify_import(&imp.specifier, path, workspace, files, imp.kind);
    let mut targets = Vec::new();
    if conditional {
        if let Some(raw) = resolved_import_edge_targets(kind, &found, imp, files) {
            targets.extend(
                raw.into_iter()
                    .filter(|target| is_graphql_document(target))
                    .map(Path::to_path_buf),
            );
        }
    }
    if package {
        let retain = inputs.plan.runtime_workspace_entries;
        let entries =
            workspace_edge_targets(&found, resolver, workspace, imp, path, retain, |local| {
                !retain && files.visible_path(local).is_some()
            });
        for entry in entries
            .into_iter()
            .flatten()
            .flat_map(|target| files.visible_paths(target))
        {
            if is_graphql_document(entry) {
                targets.push(entry.to_path_buf());
            }
            targets.extend(
                workspace
                    .linked_package_links_for_target(entry)
                    .into_iter()
                    .filter(|link| is_graphql_document(link))
                    .cloned(),
            );
        }
    }
    targets
}
