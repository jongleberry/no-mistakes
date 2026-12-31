use super::super::{GraphBuildPlan, ResolvedCallTarget};
use super::{build_native_graph, fixture_dir, has_call_edge, rel, sites_in_caller};
use crate::codebase::dependencies::extract::InvocationKind;

#[test]
fn csharp_native_invocations_preserve_identities_shadowing_and_syntax_gaps() {
    let root = fixture_dir("dotnet");
    let service = rel(&root, "src/App/Service.cs");
    let safe = rel(&root, "src/App/SafeApi.cs");
    let risky = rel(&root, "src/App/RiskyApi.cs");
    let gaps = rel(&root, "src/App/SyntaxGaps.cs");
    let unconfigured = rel(&root, "src/Unconfigured/Ignored.cs");

    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );
    assert!(graph.call_sites_in_file(&unconfigured).is_empty());

    assert!(has_call_edge(&graph, &service, "Demo.App.Service.ScopedAndStaticCalls", &service, "Demo.App.Service.OwnHelper"));
    assert!(has_call_edge(&graph, &service, "Demo.App.Service.ScopedAndStaticCalls", &safe, "Demo.Safe.Runner.Run"));
    assert!(has_call_edge(&graph, &service, "Demo.App.Service.ScopedAndStaticCalls", &safe, "Demo.Safe.Client.Send"));
    assert!(!has_call_edge(&graph, &service, "Demo.App.Service.ScopedAndStaticCalls", &risky, "Demo.Risky.Client.Send"));

    let aliased = sites_in_caller(&graph, &service, "Demo.App.Service.SameNameAndAliases");
    assert_eq!(aliased.len(), 3);
    assert!(matches!(
        &aliased[0].target,
        ResolvedCallTarget::ModuleExport { repository_target: Some(repo_target), .. }
            if repo_target.0.as_ref() == safe.as_path() && repo_target.1.as_ref() == "Demo.Safe.Runner.Run"
    ));
    assert!(matches!(
        &aliased[1].target,
        ResolvedCallTarget::ModuleExport { repository_target: Some(repo_target), .. }
            if repo_target.0.as_ref() == risky.as_path() && repo_target.1.as_ref() == "Demo.Risky.Runner.Run"
    ));
    assert!(matches!(
        &aliased[2].target,
        ResolvedCallTarget::ModuleExport { specifier, export_path, repository_target: None, .. }
            if specifier.as_ref() == "System.Diagnostics" && export_path.as_ref() == "Process.Start"
    ));

    let rep = sites_in_caller(&graph, &service, "Demo.App.Service.RepeatedCalls");
    assert_eq!(rep.len(), 2);
    assert_eq!(rep[0].line, rep[1].line);
    assert!(rep[0].offset < rep[1].offset);

    assert!(has_call_edge(&graph, &service, "Demo.App.Service.ReceiverSafe", &safe, "Demo.Safe.Client.Send"));
    assert!(!has_call_edge(&graph, &service, "Demo.App.Service.ReceiverSafe", &risky, "Demo.Risky.Client.Send"));
    assert!(has_call_edge(&graph, &service, "Demo.App.Service.ReceiverRisky", &risky, "Demo.Risky.Client.Send"));
    assert!(!has_call_edge(&graph, &service, "Demo.App.Service.ReceiverRisky", &safe, "Demo.Safe.Client.Send"));

    let shadowed = sites_in_caller(&graph, &service, "Demo.App.Service.ShadowedCall");
    assert_eq!(shadowed.len(), 2);
    assert_eq!(shadowed[0].target, ResolvedCallTarget::Unknown);
    assert!(matches!(
        &shadowed[1].target,
        ResolvedCallTarget::RepositoryFunction { file, scope }
            if file.as_ref() == service && scope.as_ref() == "Demo.App.Service.ShadowedCall.LocalHelper"
    ));

    let non_calls = sites_in_caller(&graph, &service, "Demo.App.Service.NonCallReferences");
    assert_eq!(non_calls.len(), 1);
    assert_eq!(non_calls[0].invocation, InvocationKind::Construct);

    let generics = sites_in_caller(&graph, &service, "Demo.App.Service.GenericCalls");
    assert_eq!(generics.len(), 5);
    assert_eq!(generics[0].source_callee, std::sync::Arc::from("OwnGeneric<int>"));
    assert!(matches!(
        &generics[0].target,
        ResolvedCallTarget::RepositoryFunction { file, scope }
            if file.as_ref() == service && scope.as_ref() == "Demo.App.Service.OwnGeneric"
    ));
    assert_eq!(generics[1].source_callee, std::sync::Arc::from("Run<int>"));
    assert!(matches!(
        &generics[1].target,
        ResolvedCallTarget::ModuleExport { repository_target: Some(repo_target), .. }
            if repo_target.0.as_ref() == safe.as_path() && repo_target.1.as_ref() == "Demo.Safe.Runner.Run<1>"
    ));
    assert_eq!(generics[2].source_callee, std::sync::Arc::from("RiskyRunner.Run<string>"));
    assert!(matches!(
        &generics[2].target,
        ResolvedCallTarget::ModuleExport { repository_target: Some(repo_target), .. }
            if repo_target.0.as_ref() == risky.as_path() && repo_target.1.as_ref() == "Demo.Risky.Runner.Run<1>"
    ));
    assert_eq!(generics[3].invocation, InvocationKind::Construct);
    assert_eq!(generics[4].source_callee, std::sync::Arc::from("client.Send<int>"));
    assert!(matches!(
        &generics[4].target,
        ResolvedCallTarget::ModuleExport { repository_target: Some(repo_target), .. }
            if repo_target.0.as_ref() == safe.as_path() && repo_target.1.as_ref() == "Demo.Safe.Client.Send<1>"
    ));
    assert!(!has_call_edge(&graph, &service, "Demo.App.Service.GenericCalls", &risky, "Demo.Risky.Client.Send"));

    let healthy = sites_in_caller(&graph, &gaps, "Demo.App.SyntaxGaps.HealthyAfterBroken");
    assert_eq!(healthy.len(), 1);
    assert!(matches!(
        &healthy[0].target,
        ResolvedCallTarget::ModuleExport { repository_target: Some(repo_target), .. }
            if repo_target.0.as_ref() == risky.as_path() && repo_target.1.as_ref() == "Demo.Risky.Runner.Run"
    ));
    assert!(graph
        .relevant_native_syntax_gaps(
            &gaps,
            Some("Demo.App.SyntaxGaps.HealthyAfterBroken"),
            healthy[0].offset as usize,
        )
        .is_empty());
    assert!(!has_call_edge(&graph, &gaps, "Demo.App.SyntaxGaps.BrokenRelevant", &risky, "Demo.Risky.Runner.Run"));
    assert!(!graph
        .relevant_native_syntax_gaps(&gaps, Some("Demo.App.SyntaxGaps.BrokenRelevant"), 0)
        .is_empty());
}

#[test]
fn csharp_conditional_access_local_chains_overloads_and_namespace_usings() {
    let root = fixture_dir("dotnet");
    let review = rel(&root, "src/App/ReviewFindings.cs");
    let ns_usings = rel(&root, "src/App/NamespaceUsings.cs");
    let safe = rel(&root, "src/App/SafeApi.cs");
    let risky = rel(&root, "src/App/RiskyApi.cs");
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );

    let cond = sites_in_caller(&graph, &review, "Demo.App.ReviewFindings.ConditionalAndUnrecognizedCalls");
    assert_eq!(cond.len(), 4); // service?.Send(), handler?.Invoke(), (GetHandler())(), GetHandler()
    assert!(matches!(
        &cond[0].target,
        ResolvedCallTarget::ModuleExport { repository_target: Some(repo_target), .. }
            if repo_target.0.as_ref() == safe.as_path() && repo_target.1.as_ref() == "Demo.Safe.Client.Send"
    ));
    assert_eq!(cond[1].target, ResolvedCallTarget::Unknown);
    assert_eq!(cond[2].target, ResolvedCallTarget::Unknown);

    let chains = sites_in_caller(&graph, &review, "Demo.App.ReviewFindings.LocalMemberChains");
    assert_eq!(chains.len(), 3);
    for site in &chains {
        assert_eq!(site.target, ResolvedCallTarget::Unknown, "chain `{}` must stay Unknown", site.source_callee);
        assert!(site.target_node.is_none());
    }
    assert!(!has_call_edge(&graph, &review, "Demo.App.ReviewFindings.LocalMemberChains", &risky, "Demo.Risky.Runner.Run"));
    assert!(!has_call_edge(&graph, &review, "Demo.App.ReviewFindings.LocalMemberChains", &safe, "Demo.Safe.Runner.Run"));

    let overloaded = sites_in_caller(&graph, &review, "Demo.App.ReviewFindings.CallsOverloaded");
    assert_eq!(overloaded.len(), 2);
    for (site, expected) in overloaded.iter().zip(["Demo.App.OverloadedApi.Run(int)", "Demo.App.OverloadedApi..ctor(int)"]) {
        assert!(matches!(&site.target, ResolvedCallTarget::RepositoryFunction { file, scope } if file.as_ref() == review && scope.as_ref() == expected), "{:?}", site.target);
    }
    assert!(has_call_edge(&graph, &review, "Demo.App.OverloadedApi.Run(int)", &review, "Demo.App.OverloadedApi.Run(int).Local"));
    assert!(has_call_edge(&graph, &review, "Demo.App.OverloadedApi.Run(int).Local", &review, "Demo.App.OverloadedApi.Run(int).Local.Inner"));
    assert!(has_call_edge(&graph, &review, "Demo.App.OverloadedApi.Run(int).Local.Inner", &safe, "Demo.Safe.Runner.Run"));
    assert!(!has_call_edge(&graph, &review, "Demo.App.OverloadedApi.Run(int).Local", &risky, "Demo.Risky.Runner.Run"));
    assert!(has_call_edge(&graph, &review, "Demo.App.OverloadedApi.Run(string)", &review, "Demo.App.OverloadedApi.Run(string).Local"));
    assert!(has_call_edge(&graph, &review, "Demo.App.OverloadedApi.Run(string).Local", &risky, "Demo.Risky.Runner.Run"));
    assert!(has_call_edge(&graph, &review, "Demo.App.OverloadedApi..ctor(int)", &review, "Demo.App.OverloadedApi..ctor(int).InitLocal"));
    assert!(has_call_edge(&graph, &review, "Demo.App.OverloadedApi..ctor(int).InitLocal", &safe, "Demo.Safe.Runner.Run"));
    assert!(has_call_edge(&graph, &review, "Demo.App.OverloadedApi..ctor(string)", &review, "Demo.App.OverloadedApi..ctor(string).InitLocal"));
    assert!(has_call_edge(&graph, &review, "Demo.App.OverloadedApi..ctor(string).InitLocal", &risky, "Demo.Risky.Runner.Run"));

    assert!(has_call_edge(&graph, &ns_usings, "Demo.NsA.CallerA.Call", &safe, "Demo.Safe.Runner.Run"));
    assert!(!has_call_edge(&graph, &ns_usings, "Demo.NsA.CallerA.Call", &risky, "Demo.Risky.Runner.Run"));
    assert!(has_call_edge(&graph, &ns_usings, "Demo.NsB.CallerB.Call", &risky, "Demo.Risky.Runner.Run"));
    assert!(!has_call_edge(&graph, &ns_usings, "Demo.NsB.CallerB.Call", &safe, "Demo.Safe.Runner.Run"));
}

#[test]
fn linked_internal_call_resolves_in_the_test_compilation() {
    let root = rel(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/dotnet-collisions",
    )
    .canonicalize()
    .unwrap();
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );
    let caller = rel(&root, "Specs/LinkedCaller.cs");
    let target = rel(&root, "Lib/Shared.cs");
    assert!(
        has_call_edge(
            &graph,
            &caller,
            "LinkedCaller.CheckLinked",
            &target,
            "Shared.LinkedRead"
        ),
        "{:?}",
        sites_in_caller(&graph, &caller, "LinkedCaller.CheckLinked")
    );
}

#[path = "linked_compilations.rs"]
mod linked_compilations;
