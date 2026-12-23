use super::swift_graph_scope_dotnet::{dotnet_may_serve_a_route, extract_dotnet_route_scan};
use super::{PreparedTestPlanRequest, TestFramework};
use no_mistakes::codebase::swift::{is_swift_manifest_file, is_xcode_manifest_path, SwiftFactMap};
use no_mistakes::codebase::ts_resolver::normalize_path;
use std::path::{Path, PathBuf};

/// Traversal starts for a Swift plan that cannot leave Swift: every input is a
/// Swift file or manifest, and no queue or Swift server route connects a Swift
/// consumer to another language. Such a plan needs only the Swift edges its
/// starts can reach and no .NET edges, unless the narrowed graph then shows a
/// path through .NET (`dotnet_path_is_possible`). `None` keeps the whole graph.
/// The second element carries .NET facts extracted for the route scan, so the
/// caller can check the .NET paths and a whole-graph build can reuse them.
pub(super) fn swift_only_seeds(
    request: &PreparedTestPlanRequest,
    graph_files: &no_mistakes::codebase::dependencies::graph::GraphFiles,
) -> (
    Option<no_mistakes::codebase::dependencies::graph::SwiftReverseSeeds>,
    Option<std::sync::Arc<no_mistakes::codebase::dotnet::DotnetFactMap>>,
) {
    if request.args.framework != Some(TestFramework::Swift)
        || request.changes_input.is_some()
        || request.prepared_graph_config.has_kafka_queues()
    {
        return (None, None);
    }
    let Some(facts) = request.prepared_test_projects.swift_facts() else {
        return (None, None);
    };
    let entrypoints = request
        .args
        .entrypoints
        .iter()
        .map(|entry| normalize_path(&crate::config::resolve(&request.root, Path::new(entry))));
    // `collected.files` keeps missing paths, which `changed_files` drops.
    let seeds: Vec<PathBuf> = request
        .collected
        .files
        .iter()
        .chain(&request.collected.deleted)
        .cloned()
        .chain(entrypoints)
        .collect();
    // A missing, deleted or renamed input has no facts to prove it was Swift
    // input, and a deletion's impact is carried by phantom nodes outside the
    // seeded closure.
    if seeds.iter().any(|path| !path.exists()) {
        return (None, None);
    }
    if !seeds.iter().all(|path| is_swift_input(path, facts)) {
        return (None, None);
    }
    let http_clients = || {
        facts
            .files
            .values()
            .filter(|file| !file.http_call_facts.is_empty() || !file.endpoint_paths.is_empty())
    };
    // A Swift server route lets another language depend on Swift over HTTP.
    if request.prepared_graph_config.has_project_routes()
        && http_clients().next().is_some()
        && facts.files.values().any(|file| !file.routes.is_empty())
    {
        return (None, None);
    }
    let mut expansion: Vec<PathBuf> = request.swift_manifest_analysis.seeds.clone();
    for (resolved, manifest) in &request.swift_resolved_analysis.seeds {
        expansion.extend([resolved.clone(), manifest.clone()]);
    }
    // A non-Swift file that reads a Swift input can itself serve a Swift client,
    // but only when some route target a Swift call can resolve to exists in the
    // repository. With none configured and none discoverable, no non-Swift file
    // can lead back into Swift over HTTP and the clients need no seeds.
    if request
        .prepared_graph_config
        .has_non_swift_route_targets_configured()
    {
        expansion.extend(http_clients().map(|file| file.path.clone()));
    }
    // Every seed — input or expansion — costs one reverse traversal, so the cap
    // counts every unique seed of either kind: past it the whole graph is
    // cheaper than the narrowing, and keeping it never does more work.
    let mut unique: Vec<&PathBuf> = seeds.iter().chain(expansion.iter()).collect();
    unique.sort();
    unique.dedup();
    if unique.len() > SWIFT_SEED_INPUT_CAP {
        return (None, None);
    }
    // The narrowed graph drops every .NET fact. A C# route can carry the
    // reverse path back into Swift, so keep the whole graph when one may
    // serve. C# HTTP clients need the narrowed graph to decide; see
    // `dotnet_path_is_possible`.
    let dotnet_extracted = extract_dotnet_route_scan(request, graph_files, facts);
    if let Some(extracted) = &dotnet_extracted {
        if dotnet_may_serve_a_route(request, extracted) {
            return (None, dotnet_extracted);
        }
    }
    (
        Some(
            no_mistakes::codebase::dependencies::graph::SwiftReverseSeeds {
                inputs: seeds,
                expansion,
            },
        ),
        dotnet_extracted,
    )
}

/// Every seed — input or expansion — keeps its own reverse traversal, so
/// narrowing cost grows with the total seed count while the whole graph it
/// replaces does not. Past this cap the whole graph is kept.
const SWIFT_SEED_INPUT_CAP: usize = 256;

fn is_swift_input(path: &Path, facts: &SwiftFactMap) -> bool {
    if facts.files.contains_key(path) {
        return true;
    }
    let is_resolved = path.file_name().and_then(|name| name.to_str()) == Some("Package.resolved");
    (is_swift_manifest_file(path) || is_resolved || is_xcode_manifest_path(path))
        && facts.packages.iter().any(|package| {
            path.parent() == Some(package.package_root.as_path())
                || package
                    .manifest_paths
                    .iter()
                    .any(|manifest| manifest == path)
        })
}
