use super::super::{CallTraversal, GraphBuildPlan, ResolvedCallTarget};
use super::{build_native_graph, fixture_dir, has_call_edge, rel, sites_in_caller};
use crate::codebase::dependencies::extract::InvocationKind;

#[test]
fn swift_native_invocations_preserve_identities_shadowing_and_syntax_gaps() {
    let root = fixture_dir("swift");
    let service = rel(&root, "Packages/DemoPkg/Sources/App/Service.swift");
    let safe = rel(&root, "Packages/DemoPkg/Sources/SafeKit/SafeApi.swift");
    let risky = rel(&root, "Packages/DemoPkg/Sources/RiskyKit/RiskyApi.swift");
    let gaps = rel(&root, "Packages/DemoPkg/Sources/App/SyntaxGaps.swift");
    let unconfigured = rel(&root, "Packages/UnconfiguredPkg/Sources/Ignored/Ignored.swift");

    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );
    assert!(graph.call_sites_in_file(&unconfigured).is_empty());

    assert!(has_call_edge(&graph, &service, "LocalService.callMembers", &service, "LocalService.helper"));
    assert!(has_call_edge(&graph, &service, "LocalService.callMembers", &safe, "Client.send"));
    assert!(has_call_edge(&graph, &service, "LocalService.callMembers", &risky, "Client.send"));

    let aliased = sites_in_caller(&graph, &service, "sameNameAndAliases");
    assert_eq!(aliased.len(), 3);
    assert!(matches!(
        &aliased[0].target,
        ResolvedCallTarget::ModuleExport { specifier, export_path, repository_target: Some((f, s)), .. }
            if specifier == "SafeKit" && export_path == "run" && f == &safe && s == "run"
    ));
    assert!(matches!(
        &aliased[1].target,
        ResolvedCallTarget::ModuleExport { specifier, export_path, repository_target: Some((f, s)), .. }
            if specifier == "RiskyKit" && export_path == "run" && f == &risky && s == "run"
    ));
    assert!(matches!(
        &aliased[2].target,
        ResolvedCallTarget::ModuleExport { specifier, export_path, repository_target: None, .. }
            if specifier == "Foundation" && export_path == "Process.run"
    ));

    let rep = sites_in_caller(&graph, &service, "repeatedCalls");
    assert_eq!(rep.len(), 2);
    assert_eq!(rep[0].line, rep[1].line);
    assert!(rep[0].offset < rep[1].offset);

    assert!(has_call_edge(&graph, &service, "receiverSafe", &safe, "Client.send"));
    assert!(!has_call_edge(&graph, &service, "receiverSafe", &risky, "Client.send"));
    assert!(has_call_edge(&graph, &service, "receiverRisky", &risky, "Client.send"));
    assert!(!has_call_edge(&graph, &service, "receiverRisky", &safe, "Client.send"));

    let shadowed = sites_in_caller(&graph, &service, "shadowedCall");
    assert_eq!(shadowed.len(), 2);
    assert_eq!(shadowed[0].target, ResolvedCallTarget::Unknown);
    assert!(matches!(
        &shadowed[1].target,
        ResolvedCallTarget::RepositoryFunction { file, scope }
            if file == &service && scope == "shadowedCall.localHelper"
    ));

    let non_calls = sites_in_caller(&graph, &service, "nonCallReferences");
    assert_eq!(non_calls.len(), 1);
    assert_eq!(non_calls[0].invocation, InvocationKind::Construct);

    let healthy = sites_in_caller(&graph, &gaps, "healthyAfterBroken");
    assert_eq!(healthy.len(), 1);
    assert!(matches!(
        &healthy[0].target,
        ResolvedCallTarget::ModuleExport { repository_target: Some((f, s)), .. }
            if f == &risky && s == "run"
    ));
    assert!(graph
        .relevant_native_syntax_gaps(&gaps, Some("healthyAfterBroken"), healthy[0].offset as usize)
        .is_empty());
    assert!(!has_call_edge(&graph, &gaps, "brokenRelevant", &risky, "run"));
    assert!(!graph
        .relevant_native_syntax_gaps(&gaps, Some("brokenRelevant"), 0)
        .is_empty());
    assert_eq!(graph.native_syntax_gap_files(), vec![gaps.as_path()]);

    let file_only = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            native_call_traversal: Some(CallTraversal::File),
            ..Default::default()
        },
    );
    assert!(!has_call_edge(&file_only, &service, "sameNameAndAliases", &risky, "run"));
    assert!(has_call_edge(
        &file_only,
        &service,
        "shadowedCall",
        &service,
        "shadowedCall.localHelper"
    ));
}
