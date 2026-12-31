use super::{
    graph_edge_kind_for_extracted_import, module_references, Edge, EdgeKind, GraphEdgeBuildInputs,
    GraphFactDiagnostics, GraphFiles, ImportResolution, ParsedImports, SourceStore,
};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(crate) fn is_graphql_document(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            ["graphql", "graphqls", "gql"]
                .iter()
                .any(|candidate| extension.eq_ignore_ascii_case(candidate))
        })
}

pub(super) fn resolve_imports<'a>(
    specifiers: &[String],
    path: &Path,
    graph_files: &'a GraphFiles,
    resolver: &dyn ImportResolution,
) -> (Vec<&'a Path>, Vec<String>) {
    let mut targets = Vec::new();
    let mut gaps = Vec::new();
    for specifier in specifiers {
        let visible = resolver
            .resolve(specifier, path)
            .map(|raw| graph_files.visible_paths(&raw))
            .unwrap_or_default();
        if !visible.is_empty() {
            targets.extend(visible);
        } else if let Some(target) = relative_resource(graph_files, path, specifier) {
            targets.push(target);
        } else {
            gaps.push(format!("Unresolved GraphQL import: {specifier}"));
        }
    }
    (targets, gaps)
}

// Runner inventories retain tracked deletions even when resolution fails.
fn relative_resource<'a>(files: &'a GraphFiles, path: &Path, specifier: &str) -> Option<&'a Path> {
    if !(specifier.starts_with("./") || specifier.starts_with("../"))
        || !is_graphql_document(Path::new(specifier))
    {
        return None;
    }
    let target = crate::codebase::ts_resolver::normalize_path(
        &no_mistakes_invocation::RepoPath::resolve_os_path(path.parent()?, specifier),
    );
    let candidates = files.resource_candidates();
    let index = candidates
        .binary_search_by(|file| crate::codebase::ts_source::cmp_os_str_paths(file, &target))
        .ok()?;
    Some(&candidates[index])
}

// `#import` emits an ordinary JavaScript `require`
// in the loader output, so use the project's configured import resolver rather
// than a separate repository-wide file search.
pub(super) fn expand(
    inputs: &GraphEdgeBuildInputs<'_>,
    sources: &SourceStore,
    resolver: &dyn ImportResolution,
    parsed_imports: &ParsedImports<'_>,
    imports: &[Edge],
    assets: &mut Vec<Edge>,
    diagnostics: &mut GraphFactDiagnostics,
) {
    if !inputs.plan.assets {
        return;
    }
    let mut pending: Vec<_> = assets
        .iter()
        .filter_map(|(_, to, _)| to.as_file().filter(|path| is_graphql_document(path)))
        .map(|path| (path.to_owned(), ()))
        .collect();
    if inputs.plan.imports {
        let conditional = imports.iter().filter(|(_, _, kind)| {
            matches!(
                kind,
                EdgeKind::ConditionalRequire | EdgeKind::ConditionalDynamicImport
            )
        });
        pending.extend(
            conditional
                .filter_map(|(_, to, _)| to.as_file().filter(|path| is_graphql_document(path)))
                .map(|path| (path.to_owned(), ())),
        );
    } else {
        // Asset-only plans skip import edges, so seed conditional GraphQL load
        // targets directly without emitting the conditional edges.
        pending.extend(
            conditional_seeds(parsed_imports, inputs.graph_files, resolver)
                .into_iter()
                .map(|path| (path, ())),
        );
    }
    pending.sort_unstable();
    pending.dedup();
    super::nested_assets::expand(
        inputs,
        assets,
        diagnostics,
        pending,
        |path| sources.graphql_imports(path),
        |path, _, imports| {
            let mut gaps = imports.gaps.clone();
            let (targets, unresolved) =
                resolve_imports(&imports.specifiers, path, inputs.graph_files, resolver);
            gaps.extend(unresolved);
            (targets, gaps)
        },
        is_graphql_document,
    );
}

fn conditional_seeds(
    parsed_imports: &ParsedImports<'_>,
    graph_files: &GraphFiles,
    resolver: &dyn ImportResolution,
) -> Vec<PathBuf> {
    parsed_imports
        .par_iter()
        .flat_map_iter(|(path, facts, reachable)| {
            module_references(facts)
                .filter(|imp| {
                    matches!(
                        graph_edge_kind_for_extracted_import(imp, facts, reachable),
                        Some(EdgeKind::ConditionalRequire | EdgeKind::ConditionalDynamicImport)
                    )
                })
                .flat_map(move |imp| {
                    resolver
                        .resolve(&imp.specifier, path)
                        .into_iter()
                        .flat_map(|raw| graph_files.visible_paths(&raw))
                        .filter(|target| is_graphql_document(target))
                        .map(Path::to_path_buf)
                })
        })
        .collect()
}

impl super::DepGraph {
    pub(crate) fn graphql_gaps(&self) -> impl Iterator<Item = (&Path, &str)> {
        super::nested_assets::sorted_gaps(
            self.component_resource_gaps
                .iter()
                .filter(|(file, _)| is_graphql_document(file)),
        )
    }
}
