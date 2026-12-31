use super::super::{CallTraversal, GraphBuildPlan, ResolvedCallTarget};
use super::{build_native_graph, fixture_dir, has_call_edge, rel, sites_in_caller};

#[test]
fn rust_native_invocations_preserve_identities_shadowing_and_syntax_gaps() {
    let root = fixture_dir("rust");
    let lib = rel(&root, "crates/app/src/lib.rs");
    let safe = rel(&root, "crates/app/src/safe_api.rs");
    let risky = rel(&root, "crates/app/src/risky_api.rs");
    let gaps = rel(&root, "crates/app/src/syntax_gaps.rs");
    let unconfigured = rel(&root, "crates/unconfigured/src/lib.rs");

    let disabled = build_native_graph(&root, GraphBuildPlan::default());
    assert!(disabled.resolved_call_sites().is_empty());

    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );
    assert!(graph.call_sites_in_file(&unconfigured).is_empty());

    let aliased = sites_in_caller(&graph, &lib, "same_name_and_aliases");
    assert_eq!(aliased.len(), 3);
    assert!(matches!(
        &aliased[0].target,
        ResolvedCallTarget::ModuleExport { repository_target: Some(repo_target), .. }
            if repo_target.0.as_ref() == safe.as_path() && repo_target.1.as_ref() == "run"
    ));
    assert!(matches!(
        &aliased[1].target,
        ResolvedCallTarget::ModuleExport { repository_target: Some(repo_target), .. }
            if repo_target.0.as_ref() == risky.as_path() && repo_target.1.as_ref() == "run"
    ));
    assert!(matches!(
        &aliased[2].target,
        ResolvedCallTarget::ModuleExport { specifier, export_path, repository_target: None, .. }
            if specifier.as_ref() == "std" && export_path.as_ref() == "process::Command::new"
    ));
    assert!(has_call_edge(&graph, &lib, "same_name_and_aliases", &safe, "run"));
    assert!(has_call_edge(&graph, &lib, "same_name_and_aliases", &risky, "run"));

    let rep = sites_in_caller(&graph, &lib, "repeated_calls");
    assert_eq!(rep.len(), 2);
    assert_eq!(rep[0].line, rep[1].line);
    assert!(rep[0].offset < rep[1].offset);

    let recv_safe = sites_in_caller(&graph, &lib, "receiver_safe");
    assert!(recv_safe.iter().any(|s| matches!(
        &s.target,
        ResolvedCallTarget::ModuleExport { repository_target: Some(repo_target), .. }
            if repo_target.0.as_ref() == safe.as_path() && repo_target.1.as_ref() == "Client::send"
    )));
    assert!(!has_call_edge(&graph, &lib, "receiver_safe", &risky, "Client::send"));

    let recv_risky = sites_in_caller(&graph, &lib, "receiver_risky");
    assert!(recv_risky.iter().any(|s| matches!(
        &s.target,
        ResolvedCallTarget::ModuleExport { repository_target: Some(repo_target), .. }
            if repo_target.0.as_ref() == risky.as_path() && repo_target.1.as_ref() == "Client::send"
    )));
    assert!(!has_call_edge(&graph, &lib, "receiver_risky", &safe, "Client::send"));

    let shadowed = sites_in_caller(&graph, &lib, "shadowed_call");
    assert_eq!(shadowed.len(), 2);
    assert_eq!(shadowed[0].target, ResolvedCallTarget::Unknown);
    assert!(shadowed[0].target_node.is_none());
    assert!(!has_call_edge(&graph, &lib, "shadowed_call", &risky, "run"));
    assert!(matches!(
        &shadowed[1].target,
        ResolvedCallTarget::RepositoryFunction { file, scope }
            if file.as_ref() == lib && scope.starts_with("shadowed_call::local_helper#b")
    ));

    assert!(sites_in_caller(&graph, &lib, "non_call_references").is_empty());

    let let_init = sites_in_caller(&graph, &lib, "let_init_same_name");
    assert_eq!(let_init.len(), 2);
    assert!(matches!(
        &let_init[0].target,
        ResolvedCallTarget::ModuleExport { repository_target: Some(repo_target), .. }
            if repo_target.0.as_ref() == risky.as_path() && repo_target.1.as_ref() == "run"
    ));
    assert!(has_call_edge(&graph, &lib, "let_init_same_name", &risky, "run"));
    assert_eq!(let_init[1].target, ResolvedCallTarget::Unknown);
    assert!(!has_call_edge(&graph, &lib, "let_init_same_name", &safe, "run"));

    let builders = sites_in_caller(&graph, &lib, "builder_and_result_receivers");
    assert!(builders.iter().any(|s| matches!(
        &s.target,
        ResolvedCallTarget::ModuleExport { repository_target: Some(repo_target), .. }
            if repo_target.0.as_ref() == safe.as_path() && repo_target.1.as_ref() == "ClientBuilder::send"
    )));
    assert!(has_call_edge(
        &graph,
        &lib,
        "builder_and_result_receivers",
        &safe,
        "ClientBuilder::send"
    ));
    assert!(!has_call_edge(
        &graph,
        &lib,
        "builder_and_result_receivers",
        &safe,
        "Client::send"
    ));
    assert!(!has_call_edge(
        &graph,
        &lib,
        "builder_and_result_receivers",
        &risky,
        "Client::send"
    ));
    for callee in ["unknown_builder.send", "wrapped.send", "unwrapped.send"] {
        let site = builders
            .iter()
            .find(|s| s.source_callee == std::sync::Arc::from(callee))
            .expect("receiver call site");
        assert_eq!(site.target, ResolvedCallTarget::Unknown);
    }

    assert!(!graph.native_syntax_gaps(&gaps).is_empty());
    let healthy = sites_in_caller(&graph, &gaps, "healthy_after_broken");
    assert_eq!(healthy.len(), 1);
    assert!(matches!(
        &healthy[0].target,
        ResolvedCallTarget::ModuleExport { repository_target: Some(repo_target), .. }
            if repo_target.0.as_ref() == risky.as_path() && repo_target.1.as_ref() == "run"
    ));
    assert!(graph
        .relevant_native_syntax_gaps(&gaps, Some("healthy_after_broken"), healthy[0].offset as usize)
        .is_empty());
    assert!(has_call_edge(&graph, &gaps, "healthy_after_broken", &risky, "run"));

    let broken = sites_in_caller(&graph, &gaps, "broken_relevant");
    assert!(!has_call_edge(&graph, &gaps, "broken_relevant", &risky, "run"));
    assert!(!graph
        .relevant_native_syntax_gaps(
            &gaps,
            Some("broken_relevant"),
            broken.first().map_or(0, |s| s.offset as usize),
        )
        .is_empty());

    assert!(has_call_edge(&graph, &lib, "LocalRunner::run_all", &lib, "LocalRunner::step"));
    assert!(has_call_edge(&graph, &lib, "LocalRunner::run_all", &safe, "Client::send"));
    assert!(has_call_edge(&graph, &lib, "LocalRunner::run_all", &safe, "run"));
    assert!(has_call_edge(&graph, &lib, "nested::call_super", &safe, "run"));
    assert!(has_call_edge(&graph, &lib, "nested::call_super", &lib, "LocalRunner::step"));
    assert!(has_call_edge(&graph, &lib, "nested::deep::call_super_super", &safe, "run"));

    let file_only = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            native_call_traversal: Some(CallTraversal::File),
            ..Default::default()
        },
    );
    assert!(!has_call_edge(&file_only, &lib, "same_name_and_aliases", &risky, "run"));
    let local_helper_scope = match &shadowed[1].target {
        ResolvedCallTarget::RepositoryFunction { scope, .. } => scope.as_ref(),
        other => panic!("expected local_helper target, got {other:?}"),
    };
    assert!(has_call_edge(
        &file_only,
        &lib,
        "shadowed_call",
        &lib,
        local_helper_scope
    ));
}
