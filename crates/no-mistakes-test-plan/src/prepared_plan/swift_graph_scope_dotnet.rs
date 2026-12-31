use super::{PreparedTestPlanRequest, TestFramework};
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::dependencies::graph::{GraphBuildPlan, GraphFiles};
use no_mistakes_core::codebase::dotnet::DotnetFactMap;
use no_mistakes_core::codebase::swift::SwiftFactMap;

/// True when a `.NET` test plan cannot use any Swift fact: Swift edges and
/// calls are disabled, no non-Swift route targets are configured (which also
/// disables Swift server routes), and no configured `.NET` file may serve a
/// route that a Swift HTTP client could call.
pub(super) fn dotnet_plan_needs_no_swift_facts(
    request: &PreparedTestPlanRequest,
    plan: GraphBuildPlan,
    dotnet_facts: Option<&DotnetFactMap>,
) -> bool {
    if request.args.framework != Some(TestFramework::Dotnet)
        || plan.swift
        || plan.needs_swift_calls()
        || request
            .prepared_graph_config
            .has_non_swift_route_targets_configured()
    {
        return false;
    }
    dotnet_facts.is_some_and(|facts| {
        !facts.files.values().any(|file| {
            (!file.routes.is_empty() || !file.route_handlers.is_empty())
                && request
                    .prepared_graph_config
                    .route_file_may_serve(&request.root, &file.path)
        })
    })
}

/// Lightweight check for whether any C# file in a configured `.NET` project
/// can carry a Swift plan back out of Swift: serves a route (or is unread /
/// gutted by a parse error where routes are allowed), or calls a non-Swift
/// route when such targets are configured.
pub(super) fn dotnet_may_affect_swift_plan(
    request: &PreparedTestPlanRequest,
    graph_files: &GraphFiles,
    swift_facts: &SwiftFactMap,
    session: &AnalysisSession,
) -> bool {
    let projects = request.prepared_graph_config.dotnet_projects();
    if projects.is_empty() {
        return false;
    }
    let has_swift_clients = swift_facts
        .files
        .values()
        .any(|file| !file.http_call_facts.is_empty() || !file.endpoint_paths.is_empty());
    if !has_swift_clients {
        return false;
    }
    let files = graph_files.all_shared();
    if !files
        .iter()
        .any(|path| path.extension().and_then(|ext| ext.to_str()) == Some("cs"))
    {
        return false;
    }
    let check_http_calls = request
        .prepared_graph_config
        .has_non_swift_route_targets_configured();
    no_mistakes_core::codebase::dotnet::dotnet_may_affect_swift_plan(
        &request.root,
        &files,
        projects,
        &request.sources,
        session,
        check_http_calls,
        |path| {
            request
                .prepared_graph_config
                .route_file_may_serve(&request.root, path)
        },
    )
}
