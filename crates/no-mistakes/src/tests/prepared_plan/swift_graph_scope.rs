use super::{PreparedTestPlanRequest, TestFramework};
use no_mistakes::codebase::swift::{is_swift_manifest_file, is_xcode_manifest_path, SwiftFactMap};
use no_mistakes::codebase::ts_resolver::normalize_path;
use std::path::{Path, PathBuf};

/// Traversal starts for a Swift plan that cannot leave Swift: every input is a
/// Swift file or manifest, and no queue or Swift server route connects a Swift
/// consumer to another language. Such a plan needs only the Swift edges its
/// starts can reach, and no .NET graph. `None` keeps the whole graph.
/// The second element carries .NET facts extracted for the route scan, so a
/// whole-graph build can reuse them instead of extracting again.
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
    // A C# route can carry the reverse path back into Swift, and the narrowed
    // graph drops every .NET fact. The facts exist only through extraction,
    // so when the repository admits the question — Swift HTTP clients plus
    // configured .NET projects covering .cs files — extract them here and
    // keep the whole graph when any eligible file serves a route. The scan
    // reads the real route facts; no text scan can match them without losing
    // recall. The extraction is returned for the whole-graph build to reuse.
    let dotnet_extracted = extract_dotnet_route_scan(request, graph_files, facts);
    if let Some(extracted) = &dotnet_extracted {
        let may_serve = |path: &Path| {
            request
                .prepared_graph_config
                .route_file_may_serve(&request.root, path)
        };
        // A parse error alone does not make a file uncertain: the scan reads
        // the same extraction the whole graph would, so a route error
        // recovery hides is one the whole graph cannot see either — the
        // narrowed plan drops nothing main would have selected. A file
        // recovery gutted entirely, or one that could not be read at all,
        // cannot prove it serves no routes.
        let uncertain = extracted.files.values().any(|file| {
            may_serve(&file.path) && (!file.routes.is_empty() || dotnet_file_facts_gutted(file))
        }) || extracted.unread_files.iter().any(|path| may_serve(path));
        if uncertain {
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
        None,
    )
}

/// Error recovery gutted the file: the parser flagged errors and extraction
/// recovered none of the content a C# file carries — no type or member
/// declarations, no imports, no references. Partial facts are not enough to
/// keep the whole graph: they are the same facts the whole graph itself would
/// plan from.
fn dotnet_file_facts_gutted(file: &no_mistakes::codebase::dotnet::DotnetFileFacts) -> bool {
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

/// Extract .NET facts for the route scan, but only when the repository can
/// carry a Swift HTTP call into a C# route at all: Swift HTTP clients exist,
/// .NET projects are configured, and .cs files are present. Anything less
/// makes C# routes impossible and the extraction pure waste.
fn extract_dotnet_route_scan(
    request: &PreparedTestPlanRequest,
    graph_files: &no_mistakes::codebase::dependencies::graph::GraphFiles,
    swift_facts: &SwiftFactMap,
) -> Option<std::sync::Arc<no_mistakes::codebase::dotnet::DotnetFactMap>> {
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
