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
        ResolvedCallTarget::ModuleExport { specifier, export_path, repository_target: Some(repo_target), .. }
            if specifier.as_ref() == "SafeKit" && export_path.as_ref() == "run" && repo_target.0.as_ref() == safe.as_path() && repo_target.1.as_ref() == "run"
    ));
    assert!(matches!(
        &aliased[1].target,
        ResolvedCallTarget::ModuleExport { specifier, export_path, repository_target: Some(repo_target), .. }
            if specifier.as_ref() == "RiskyKit" && export_path.as_ref() == "run" && repo_target.0.as_ref() == risky.as_path() && repo_target.1.as_ref() == "run"
    ));
    assert!(matches!(
        &aliased[2].target,
        ResolvedCallTarget::ModuleExport { specifier, export_path, repository_target: None, .. }
            if specifier.as_ref() == "Foundation" && export_path.as_ref() == "Process.run"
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
            if file.as_ref() == service && scope.starts_with("shadowedCall.localHelper#b")
    ));

    let non_calls = sites_in_caller(&graph, &service, "nonCallReferences");
    assert_eq!(non_calls.len(), 1);
    assert_eq!(non_calls[0].invocation, InvocationKind::Construct);

    let healthy = sites_in_caller(&graph, &gaps, "healthyAfterBroken");
    assert_eq!(healthy.len(), 1);
    assert!(matches!(
        &healthy[0].target,
        ResolvedCallTarget::ModuleExport { repository_target: Some(repo_target), .. }
            if repo_target.0.as_ref() == risky.as_path() && repo_target.1.as_ref() == "run"
    ));
    assert!(graph
        .relevant_native_syntax_gaps(&gaps, Some("healthyAfterBroken"), healthy[0].offset as usize)
        .is_empty());
    assert!(!has_call_edge(&graph, &gaps, "brokenRelevant", &risky, "run"));
    assert!(!graph
        .relevant_native_syntax_gaps(&gaps, Some("brokenRelevant"), 0)
        .is_empty());
    assert!(graph.native_syntax_gap_files().contains(&gaps.as_path()));

    let file_only = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            native_call_traversal: Some(CallTraversal::File),
            ..Default::default()
        },
    );
    assert!(!has_call_edge(&file_only, &service, "sameNameAndAliases", &risky, "run"));
    let local_helper_scope = match &shadowed[1].target {
        ResolvedCallTarget::RepositoryFunction { scope, .. } => scope.as_ref(),
        other => panic!("expected localHelper target, got {other:?}"),
    };
    assert!(has_call_edge(
        &file_only,
        &service,
        "shadowedCall",
        &service,
        local_helper_scope
    ));
}

#[test]
fn swift_nested_typealias_unrecognized_calls_local_chains_and_pattern_shadowing() {
    let root = fixture_dir("swift");
    let review = rel(&root, "Packages/DemoPkg/Sources/App/ReviewFindings.swift");
    let risky = rel(&root, "Packages/DemoPkg/Sources/RiskyKit/RiskyApi.swift");
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );

    let ctor = sites_in_caller(&graph, &review, "nestedTypealiasCtor");
    assert_eq!(ctor.len(), 1);
    assert_eq!(ctor[0].invocation, InvocationKind::Construct);
    assert!(has_call_edge(&graph, &review, "nestedTypealiasCtor", &review, "Outer.Inner.init"));

    let unrec = sites_in_caller(&graph, &review, "unrecognizedSwiftCalls");
    assert_eq!(unrec.len(), 4);
    assert_eq!(
        unrec.iter().find(|s| s.source_callee == std::sync::Arc::from("(getHandler())")).unwrap().target,
        ResolvedCallTarget::Unknown
    );
    assert_eq!(
        unrec.iter().find(|s| s.source_callee == std::sync::Arc::from("getClient().send")).unwrap().target,
        ResolvedCallTarget::Unknown
    );

    let chains = sites_in_caller(&graph, &review, "ChainOwner.localChains");
    assert_eq!(chains.len(), 3);
    for site in &chains {
        assert_eq!(site.target, ResolvedCallTarget::Unknown, "chain `{}` must stay Unknown", site.source_callee);
        assert!(site.target_node.is_none());
    }

    let pats = sites_in_caller(&graph, &review, "swiftPatternShadowing");
    // if-let => Unknown; else => RiskyKit.run; for => Unknown; switch .some => Unknown; switch .none => RiskyKit.run
    assert_eq!(pats.len(), 5);
    assert_eq!(pats[0].target, ResolvedCallTarget::Unknown);
    assert!(matches!(&pats[1].target, ResolvedCallTarget::ModuleExport { repository_target: Some(repo_target), .. } if repo_target.0.as_ref() == risky.as_path() && repo_target.1.as_ref() == "run"));
    assert_eq!(pats[2].target, ResolvedCallTarget::Unknown);
    assert_eq!(pats[3].target, ResolvedCallTarget::Unknown);
    assert!(matches!(&pats[4].target, ResolvedCallTarget::ModuleExport { repository_target: Some(repo_target), .. } if repo_target.0.as_ref() == risky.as_path() && repo_target.1.as_ref() == "run"));

    let guard_sites = sites_in_caller(&graph, &review, "swiftGuardShadowing");
    assert_eq!(guard_sites.len(), 2);
    assert!(matches!(&guard_sites[0].target, ResolvedCallTarget::ModuleExport { repository_target: Some(repo_target), .. } if repo_target.0.as_ref() == risky.as_path() && repo_target.1.as_ref() == "run"));
    assert_eq!(guard_sites[1].target, ResolvedCallTarget::Unknown);
}
