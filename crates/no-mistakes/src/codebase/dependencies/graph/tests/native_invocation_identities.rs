use super::super::*;
use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::ts_resolver::TsConfig;
use std::path::{Path, PathBuf};

fn fixture_dir(sub: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures/native-invocation-identities")
            .join(sub),
    )
}

fn build_native_graph(root: &Path, plan: GraphBuildPlan) -> DepGraph {
    let files = crate::codebase::ts_source::discover_visible_paths(root);
    let graph_files = GraphFiles::from_files(files);
    DepGraph::build_with_plan_files_config_and_facts(
        root,
        &TsConfig::default(),
        plan,
        &graph_files,
        None,
        None,
    )
    .expect("native graph build")
}

fn sites_in_caller<'a>(
    graph: &'a DepGraph,
    file: &Path,
    caller: &str,
) -> Vec<&'a ResolvedCallSite> {
    graph
        .call_sites_in_file(file)
        .iter()
        .filter(|s| s.caller.as_deref() == Some(caller))
        .collect()
}

fn has_call_edge(
    graph: &DepGraph,
    from_file: &Path,
    from_sym: &str,
    to_file: &Path,
    to_sym: &str,
) -> bool {
    let from = NodeId::symbol(from_file, from_sym);
    let to = NodeId::symbol(to_file, to_sym);
    graph.dependencies_of_node(&from).is_some_and(|deps| {
        deps.iter()
            .any(|(node, kind)| node == &to && *kind == EdgeKind::Call)
    })
}

#[test]
fn rust_native_invocations_preserve_identities_shadowing_and_syntax_gaps() {
    let root = fixture_dir("rust");
    let lib = root.join("crates/app/src/lib.rs");
    let safe = root.join("crates/app/src/safe_api.rs");
    let risky = root.join("crates/app/src/risky_api.rs");
    let gaps = root.join("crates/app/src/syntax_gaps.rs");
    let unconfigured = root.join("crates/unconfigured/src/lib.rs");

    // Disabled plan collects zero native call sites.
    let disabled = build_native_graph(&root, GraphBuildPlan::default());
    assert!(disabled.resolved_call_sites().is_empty());

    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );

    // Configured-root gating: unconfigured crate is excluded.
    assert!(graph.call_sites_in_file(&unconfigured).is_empty());

    // Same-name APIs, import aliases, and external crate target.
    let same = sites_in_caller(&graph, &lib, "same_name_and_aliases");
    assert_eq!(same.len(), 3);
    assert!(matches!(
        &same[0].target,
        ResolvedCallTarget::ModuleExport {
            repository_target: Some((f, s)), ..
        } if f == &safe && s == "run"
    ));
    assert!(matches!(
        &same[1].target,
        ResolvedCallTarget::ModuleExport {
            repository_target: Some((f, s)), ..
        } if f == &risky && s == "run"
    ));
    assert!(matches!(
        &same[2].target,
        ResolvedCallTarget::ModuleExport {
            specifier, export_path, repository_target: None, ..
        } if specifier == "std" && export_path == "process::Command::new"
    ));
    assert!(has_call_edge(
        &graph,
        &lib,
        "same_name_and_aliases",
        &safe,
        "run"
    ));
    assert!(has_call_edge(
        &graph,
        &lib,
        "same_name_and_aliases",
        &risky,
        "run"
    ));

    // Repeated calls on the same line retain distinct byte offsets.
    let rep = sites_in_caller(&graph, &lib, "repeated_calls");
    assert_eq!(rep.len(), 2);
    assert_eq!(rep[0].line, rep[1].line);
    assert!(rep[0].offset < rep[1].offset);

    // Same receiver name `client` bound to different types in two functions.
    let recv_safe = sites_in_caller(&graph, &lib, "receiver_safe");
    assert!(recv_safe.iter().any(|s| matches!(
        &s.target,
        ResolvedCallTarget::ModuleExport { repository_target: Some((f, sc)), .. }
            if f == &safe && sc == "Client::send"
    )));
    assert!(!has_call_edge(
        &graph,
        &lib,
        "receiver_safe",
        &risky,
        "Client::send"
    ));

    let recv_risky = sites_in_caller(&graph, &lib, "receiver_risky");
    assert!(recv_risky.iter().any(|s| matches!(
        &s.target,
        ResolvedCallTarget::ModuleExport { repository_target: Some((f, sc)), .. }
            if f == &risky && sc == "Client::send"
    )));
    assert!(!has_call_edge(
        &graph,
        &lib,
        "receiver_risky",
        &safe,
        "Client::send"
    ));

    // Parameter shadowing prevents matching imported `risky_alias`; nested fn resolves locally.
    let shadowed = sites_in_caller(&graph, &lib, "shadowed_call");
    assert_eq!(shadowed.len(), 2);
    assert_eq!(shadowed[0].target, ResolvedCallTarget::Unknown);
    assert!(shadowed[0].target_node.is_none());
    assert!(!has_call_edge(&graph, &lib, "shadowed_call", &risky, "run"));
    assert!(matches!(
        &shadowed[1].target,
        ResolvedCallTarget::RepositoryFunction { file, scope }
            if file == &lib && scope == "shadowed_call::local_helper"
    ));

    // Non-call references produce zero invocations.
    assert!(sites_in_caller(&graph, &lib, "non_call_references").is_empty());

    // Unrelated vs relevant syntax errors.
    assert!(!graph.native_syntax_gaps(&gaps).is_empty());
    let healthy = sites_in_caller(&graph, &gaps, "healthy_after_broken");
    assert_eq!(healthy.len(), 1);
    assert!(matches!(
        &healthy[0].target,
        ResolvedCallTarget::ModuleExport { repository_target: Some((f, s)), .. }
            if f == &risky && s == "run"
    ));
    assert!(graph
        .relevant_native_syntax_gaps(
            &gaps,
            Some("healthy_after_broken"),
            healthy[0].offset as usize
        )
        .is_empty());
    assert!(has_call_edge(
        &graph,
        &gaps,
        "healthy_after_broken",
        &risky,
        "run"
    ));

    let broken = sites_in_caller(&graph, &gaps, "broken_relevant");
    assert!(!has_call_edge(
        &graph,
        &gaps,
        "broken_relevant",
        &risky,
        "run"
    ));
    assert!(!graph
        .relevant_native_syntax_gaps(
            &gaps,
            Some("broken_relevant"),
            broken.first().map_or(0, |s| s.offset as usize)
        )
        .is_empty());

    // File traversal omits cross-file Call edges while preserving file-local ones.
    let file_only = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            native_call_traversal: Some(CallTraversal::File),
            ..Default::default()
        },
    );
    assert!(!has_call_edge(
        &file_only,
        &lib,
        "same_name_and_aliases",
        &risky,
        "run"
    ));
    assert!(has_call_edge(
        &file_only,
        &lib,
        "shadowed_call",
        &lib,
        "shadowed_call::local_helper"
    ));
}

#[test]
fn csharp_native_invocations_preserve_identities_shadowing_and_syntax_gaps() {
    let root = fixture_dir("dotnet");
    let service = root.join("src/App/Service.cs");
    let safe = root.join("src/App/SafeApi.cs");
    let risky = root.join("src/App/RiskyApi.cs");
    let gaps = root.join("src/App/SyntaxGaps.cs");
    let unconfigured = root.join("src/Unconfigured/Ignored.cs");

    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );

    assert!(graph.call_sites_in_file(&unconfigured).is_empty());

    // Same-name APIs, using aliases, and external BCL target.
    let same = sites_in_caller(&graph, &service, "Demo.App.Service.SameNameAndAliases");
    assert_eq!(same.len(), 3);
    assert!(matches!(
        &same[0].target,
        ResolvedCallTarget::ModuleExport { repository_target: Some((f, s)), .. }
            if f == &safe && s == "Demo.Safe.Runner.Run"
    ));
    assert!(matches!(
        &same[1].target,
        ResolvedCallTarget::ModuleExport { repository_target: Some((f, s)), .. }
            if f == &risky && s == "Demo.Risky.Runner.Run"
    ));
    assert!(matches!(
        &same[2].target,
        ResolvedCallTarget::ModuleExport { specifier, export_path, repository_target: None, .. }
            if specifier == "System.Diagnostics" && export_path == "Process.Start"
    ));

    // Repeated calls on the same line retain distinct offsets.
    let rep = sites_in_caller(&graph, &service, "Demo.App.Service.RepeatedCalls");
    assert_eq!(rep.len(), 2);
    assert_eq!(rep[0].line, rep[1].line);
    assert!(rep[0].offset < rep[1].offset);

    // Scoped receiver types do not pool across methods.
    assert!(has_call_edge(
        &graph,
        &service,
        "Demo.App.Service.ReceiverSafe",
        &safe,
        "Demo.Safe.Client.Send"
    ));
    assert!(!has_call_edge(
        &graph,
        &service,
        "Demo.App.Service.ReceiverSafe",
        &risky,
        "Demo.Risky.Client.Send"
    ));
    assert!(has_call_edge(
        &graph,
        &service,
        "Demo.App.Service.ReceiverRisky",
        &risky,
        "Demo.Risky.Client.Send"
    ));
    assert!(!has_call_edge(
        &graph,
        &service,
        "Demo.App.Service.ReceiverRisky",
        &safe,
        "Demo.Safe.Client.Send"
    ));

    // Shadowed parameter + local function.
    let shadowed = sites_in_caller(&graph, &service, "Demo.App.Service.ShadowedCall");
    assert_eq!(shadowed.len(), 2);
    assert_eq!(shadowed[0].target, ResolvedCallTarget::Unknown);
    assert!(matches!(
        &shadowed[1].target,
        ResolvedCallTarget::RepositoryFunction { file, scope }
            if file == &service && scope == "Demo.App.Service.ShadowedCall.LocalHelper"
    ));

    // Non-call method/delegate references emit no Call sites (only `new RiskyClient()` Construct).
    let non_calls = sites_in_caller(&graph, &service, "Demo.App.Service.NonCallReferences");
    assert_eq!(non_calls.len(), 1);
    assert_eq!(non_calls[0].invocation, InvocationKind::Construct);

    // Unrelated vs relevant syntax errors.
    let healthy = sites_in_caller(&graph, &gaps, "Demo.App.SyntaxGaps.HealthyAfterBroken");
    assert_eq!(healthy.len(), 1);
    assert!(matches!(
        &healthy[0].target,
        ResolvedCallTarget::ModuleExport { repository_target: Some((f, s)), .. }
            if f == &risky && s == "Demo.Risky.Runner.Run"
    ));
    assert!(graph
        .relevant_native_syntax_gaps(
            &gaps,
            Some("Demo.App.SyntaxGaps.HealthyAfterBroken"),
            healthy[0].offset as usize
        )
        .is_empty());
    assert!(!has_call_edge(
        &graph,
        &gaps,
        "Demo.App.SyntaxGaps.BrokenRelevant",
        &risky,
        "Demo.Risky.Runner.Run"
    ));
    assert!(!graph
        .relevant_native_syntax_gaps(&gaps, Some("Demo.App.SyntaxGaps.BrokenRelevant"), 0)
        .is_empty());
}

#[test]
fn swift_native_invocations_preserve_identities_shadowing_and_syntax_gaps() {
    let root = fixture_dir("swift");
    let service = root.join("Packages/DemoPkg/Sources/App/Service.swift");
    let safe = root.join("Packages/DemoPkg/Sources/SafeKit/SafeApi.swift");
    let risky = root.join("Packages/DemoPkg/Sources/RiskyKit/RiskyApi.swift");
    let gaps = root.join("Packages/DemoPkg/Sources/App/SyntaxGaps.swift");
    let unconfigured = root.join("Packages/UnconfiguredPkg/Sources/Ignored/Ignored.swift");

    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );

    assert!(graph.call_sites_in_file(&unconfigured).is_empty());

    // Same-name APIs across targets + external Foundation target.
    let same = sites_in_caller(&graph, &service, "sameNameAndAliases");
    assert_eq!(same.len(), 3);
    assert!(matches!(
        &same[0].target,
        ResolvedCallTarget::ModuleExport { specifier, export_path, repository_target: Some((f, s)), .. }
            if specifier == "SafeKit" && export_path == "run" && f == &safe && s == "run"
    ));
    assert!(matches!(
        &same[1].target,
        ResolvedCallTarget::ModuleExport { specifier, export_path, repository_target: Some((f, s)), .. }
            if specifier == "RiskyKit" && export_path == "run" && f == &risky && s == "run"
    ));
    assert!(matches!(
        &same[2].target,
        ResolvedCallTarget::ModuleExport { specifier, export_path, repository_target: None, .. }
            if specifier == "Foundation" && export_path == "Process.run"
    ));

    // Repeated calls on the same line retain distinct offsets.
    let rep = sites_in_caller(&graph, &service, "repeatedCalls");
    assert_eq!(rep.len(), 2);
    assert_eq!(rep[0].line, rep[1].line);
    assert!(rep[0].offset < rep[1].offset);

    // Same receiver name `client` bound to different typealiases in two functions.
    assert!(has_call_edge(
        &graph,
        &service,
        "receiverSafe",
        &safe,
        "Client.send"
    ));
    assert!(!has_call_edge(
        &graph,
        &service,
        "receiverSafe",
        &risky,
        "Client.send"
    ));
    assert!(has_call_edge(
        &graph,
        &service,
        "receiverRisky",
        &risky,
        "Client.send"
    ));
    assert!(!has_call_edge(
        &graph,
        &service,
        "receiverRisky",
        &safe,
        "Client.send"
    ));

    // Parameter shadowing + local nested function.
    let shadowed = sites_in_caller(&graph, &service, "shadowedCall");
    assert_eq!(shadowed.len(), 2);
    assert_eq!(shadowed[0].target, ResolvedCallTarget::Unknown);
    assert!(matches!(
        &shadowed[1].target,
        ResolvedCallTarget::RepositoryFunction { file, scope }
            if file == &service && scope == "shadowedCall.localHelper"
    ));

    // Non-call references emit no Call sites (only `RiskyAlias()` Construct).
    let non_calls = sites_in_caller(&graph, &service, "nonCallReferences");
    assert_eq!(non_calls.len(), 1);
    assert_eq!(non_calls[0].invocation, InvocationKind::Construct);

    // Unrelated vs relevant syntax errors.
    let healthy = sites_in_caller(&graph, &gaps, "healthyAfterBroken");
    assert_eq!(healthy.len(), 1);
    assert!(matches!(
        &healthy[0].target,
        ResolvedCallTarget::ModuleExport { repository_target: Some((f, s)), .. }
            if f == &risky && s == "run"
    ));
    assert!(graph
        .relevant_native_syntax_gaps(
            &gaps,
            Some("healthyAfterBroken"),
            healthy[0].offset as usize
        )
        .is_empty());
    assert!(!has_call_edge(
        &graph,
        &gaps,
        "brokenRelevant",
        &risky,
        "run"
    ));
    assert!(!graph
        .relevant_native_syntax_gaps(&gaps, Some("brokenRelevant"), 0)
        .is_empty());
    assert_eq!(graph.native_syntax_gap_files(), vec![gaps.as_path()]);

    // File traversal omits cross-file Call edges while preserving file-local ones.
    let file_only = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            native_call_traversal: Some(CallTraversal::File),
            ..Default::default()
        },
    );
    assert!(!has_call_edge(
        &file_only,
        &service,
        "sameNameAndAliases",
        &risky,
        "run"
    ));
    assert!(has_call_edge(
        &file_only,
        &service,
        "shadowedCall",
        &service,
        "shadowedCall.localHelper"
    ));
}

#[test]
fn native_call_plan_merges_traversal_widening() {
    let mut plan = GraphBuildPlan {
        native_calls: true,
        native_call_traversal: Some(CallTraversal::File),
        ..Default::default()
    };
    plan.include(GraphBuildPlan {
        native_calls: true,
        native_call_traversal: Some(CallTraversal::Direct),
        ..Default::default()
    });
    assert_eq!(plan.native_call_traversal, Some(CallTraversal::Direct));
    plan.include(GraphBuildPlan {
        native_calls: true,
        native_call_traversal: Some(CallTraversal::Transitive),
        ..Default::default()
    });
    assert_eq!(plan.native_call_traversal, Some(CallTraversal::Transitive));
}
