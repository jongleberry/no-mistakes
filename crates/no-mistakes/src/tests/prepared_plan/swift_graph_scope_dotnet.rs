use super::PreparedTestPlanRequest;
use no_mistakes::codebase::dependencies::graph::{DepGraph, GraphFiles, NodeId};
use no_mistakes::codebase::dotnet::{DotnetFactMap, DotnetFileFacts};
use no_mistakes::codebase::swift::SwiftFactMap;
use std::sync::Arc;

/// Extract .NET facts for a Swift plan, but only when the repository can carry
/// a Swift HTTP call into .NET at all: Swift HTTP clients exist, .NET projects
/// are configured, and .cs files are present. Without a Swift client no path
/// leads from a non-Swift file back to a Swift test.
pub(super) fn extract_dotnet_route_scan(
    request: &PreparedTestPlanRequest,
    graph_files: &GraphFiles,
    swift_facts: &SwiftFactMap,
) -> Option<Arc<DotnetFactMap>> {
    let projects = request.prepared_graph_config.dotnet_projects();
    if projects.is_empty() {
        return None;
    }
    let has_swift_clients = swift_facts
        .files
        .values()
        .any(|file| !file.http_call_facts.is_empty() || !file.endpoint_paths.is_empty());
    if !has_swift_clients {
        return None;
    }
    let files = graph_files.all_shared();
    if !files
        .iter()
        .any(|path| path.extension().and_then(|ext| ext.to_str()) == Some("cs"))
    {
        return None;
    }
    let session = no_mistakes::codebase::analysis_session::AnalysisSession::new(
        crate::diagnostics::current(),
    );
    let sources = request.visible_paths.source_store_for(&request.root);
    Some(session.dotnet_facts_with_options(
        &request.root,
        &files,
        projects,
        &sources,
        request.graph_plan.native_calls,
    ))
}

/// A parse error alone does not make a file uncertain: the scan reads the same
/// extraction the whole graph would, so a route error recovery hides is one the
/// whole graph cannot see either. A file recovery gutted entirely, or one that
/// could not be read at all, cannot prove it serves no routes.
pub(super) fn dotnet_may_serve_a_route(
    request: &PreparedTestPlanRequest,
    facts: &DotnetFactMap,
) -> bool {
    let may_serve = |path: &std::path::Path| {
        request
            .prepared_graph_config
            .route_file_may_serve(&request.root, path)
    };
    facts.files.values().any(|file| {
        may_serve(&file.path) && (!file.routes.is_empty() || dotnet_file_facts_gutted(file))
    }) || facts.unread_files.iter().any(|path| may_serve(path))
}

/// Whether a path can go into .NET and come back out, which a narrowed graph
/// without .NET edges cannot follow. It goes in where a C# file calls a route
/// that is not C#. It comes back out where any other file depends on a C#
/// source file, for example by reading or importing it; `narrowed` holds all of
/// those edges, because only .NET and Swift edges are left out of it. Without
/// both, no dependent of a changed Swift file is reached through .NET.
pub(super) fn dotnet_path_is_possible(
    request: &PreparedTestPlanRequest,
    facts: &DotnetFactMap,
    narrowed: &DepGraph,
) -> bool {
    request
        .prepared_graph_config
        .has_non_swift_route_targets_configured()
        && facts
            .files
            .values()
            .any(|file| !file.http_calls.is_empty() || !file.http_call_facts.is_empty())
        && facts.files.keys().any(|path| {
            narrowed
                .dependents_of_node(&NodeId::file(path.clone()))
                .is_some_and(|dependents| !dependents.is_empty())
        })
}

/// Error recovery gutted the file: the parser flagged errors and extraction
/// recovered none of the content a C# file carries — no type or member
/// declarations, no imports, no references. Partial facts are not enough to
/// keep the whole graph: they are the same facts the whole graph itself would
/// plan from.
fn dotnet_file_facts_gutted(file: &DotnetFileFacts) -> bool {
    // Evaluate every emptiness check unconditionally — a short-circuiting
    // conjunction leaves the later branches untestable, since real files
    // almost always fail one of the first two conditions.
    file.has_parse_error
        && [
            file.declarations.is_empty(),
            file.usings.is_empty(),
            file.global_usings.is_empty(),
            file.references.is_empty(),
            file.methods.is_empty(),
            file.routes.is_empty(),
            file.route_handlers.is_empty(),
            file.namespaces.is_empty(),
        ]
        .into_iter()
        .all(|empty| empty)
}
