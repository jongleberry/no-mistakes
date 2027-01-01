use super::{
    CoreIndependentEdges, EdgeKind, GraphEdgeBuildInputs, GraphFactDiagnostics, GraphFiles,
    ImportResolution, ParsedImports, SourceStore,
};
use crate::codebase::workspace_resolution::{IndexedWorkspaceMap, WorkspaceLoadKind};
use std::path::Path;

mod seeds;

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
    workspace: &IndexedWorkspaceMap,
) -> (Vec<&'a Path>, Vec<String>) {
    let mut targets = Vec::new();
    let mut gaps = Vec::new();
    for specifier in specifiers {
        let mut visible = resolver
            .resolve(specifier, path)
            .map(|raw| graph_files.visible_paths(&raw))
            .unwrap_or_default();
        // Loader directives become require() calls. Keep local aliases first,
        // then match manifest targets against the same inventory, including
        // tracked deletions that the filesystem resolver cannot see.
        if visible.is_empty() && !specifier.starts_with('.') {
            for entry in workspace.named_paths_for_load(
                specifier,
                path,
                WorkspaceLoadKind::Require,
                resolver.custom_conditions(path),
            ) {
                visible = graph_files.visible_paths(&entry);
                if visible.is_empty() && is_graphql_document(&entry) {
                    visible.extend(resource_candidate(graph_files, &entry));
                }
                if !visible.is_empty() {
                    break;
                }
            }
        }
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
    resource_candidate(files, &target)
}

fn resource_candidate<'a>(files: &'a GraphFiles, target: &Path) -> Option<&'a Path> {
    let candidates = files.resource_candidates();
    let index = candidates
        .binary_search_by(|file| crate::codebase::ts_source::cmp_os_str_paths(file, target))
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
    workspace: &IndexedWorkspaceMap,
    core: &mut CoreIndependentEdges,
    diagnostics: &mut GraphFactDiagnostics,
) {
    if !inputs.plan.assets {
        return;
    }
    let mut pending = Vec::new();
    seeds::extend_edge_seeds(&mut pending, &core.assets, |_| true);
    if inputs.plan.imports {
        seeds::extend_edge_seeds(&mut pending, &core.imports, |kind| {
            matches!(
                kind,
                EdgeKind::ConditionalRequire | EdgeKind::ConditionalDynamicImport
            )
        });
    }
    if inputs.plan.workspace {
        seeds::extend_edge_seeds(&mut pending, &core.workspace, |kind| {
            kind == EdgeKind::WorkspaceImport
        });
    }
    if !inputs.plan.imports || !inputs.plan.workspace {
        // Resolve omitted import and workspace GraphQL seeds without emitting
        // those edges in filtered outputs.
        pending.extend(
            seeds::missing_edge_seeds(inputs, parsed_imports, workspace, resolver)
                .into_iter()
                .map(|path| (path, ())),
        );
    }
    pending.sort_unstable();
    pending.dedup();
    super::nested_assets::expand(
        inputs,
        &mut core.assets,
        pending,
        |path| sources.graphql_imports(path),
        |path, _, imports| {
            let mut gaps = imports.gaps.clone();
            let (targets, unresolved) = resolve_imports(
                &imports.specifiers,
                path,
                inputs.graph_files,
                resolver,
                workspace,
            );
            gaps.extend(unresolved);
            (targets, gaps)
        },
        is_graphql_document,
        |path, gaps| {
            super::nested_assets::record_string_gaps(
                &mut diagnostics.component_resource_gaps,
                path,
                gaps,
            );
        },
    );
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
