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
        ResolvedCallTarget::ModuleExport { repository_target: Some((f, s)), .. }
            if f == &safe && s == "run"
    ));
    assert!(matches!(
        &aliased[1].target,
        ResolvedCallTarget::ModuleExport { repository_target: Some((f, s)), .. }
            if f == &risky && s == "run"
    ));
    assert!(matches!(
        &aliased[2].target,
        ResolvedCallTarget::ModuleExport { specifier, export_path, repository_target: None, .. }
            if specifier == "std" && export_path == "process::Command::new"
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
        ResolvedCallTarget::ModuleExport { repository_target: Some((f, sc)), .. }
            if f == &safe && sc == "Client::send"
    )));
    assert!(!has_call_edge(&graph, &lib, "receiver_safe", &risky, "Client::send"));

    let recv_risky = sites_in_caller(&graph, &lib, "receiver_risky");
    assert!(recv_risky.iter().any(|s| matches!(
        &s.target,
        ResolvedCallTarget::ModuleExport { repository_target: Some((f, sc)), .. }
            if f == &risky && sc == "Client::send"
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
            if file == &lib && scope.starts_with("shadowed_call::local_helper#b")
    ));

    assert!(sites_in_caller(&graph, &lib, "non_call_references").is_empty());

    let let_init = sites_in_caller(&graph, &lib, "let_init_same_name");
    assert_eq!(let_init.len(), 2);
    assert!(matches!(
        &let_init[0].target,
        ResolvedCallTarget::ModuleExport { repository_target: Some((f, s)), .. }
            if f == &risky && s == "run"
    ));
    assert!(has_call_edge(&graph, &lib, "let_init_same_name", &risky, "run"));
    assert_eq!(let_init[1].target, ResolvedCallTarget::Unknown);
    assert!(!has_call_edge(&graph, &lib, "let_init_same_name", &safe, "run"));

    let builders = sites_in_caller(&graph, &lib, "builder_and_result_receivers");
    assert!(builders.iter().any(|s| matches!(
        &s.target,
        ResolvedCallTarget::ModuleExport { repository_target: Some((f, sc)), .. }
            if f == &safe && sc == "ClientBuilder::send"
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
            .find(|s| s.source_callee == callee)
            .expect("receiver call site");
        assert_eq!(site.target, ResolvedCallTarget::Unknown);
    }

    assert!(!graph.native_syntax_gaps(&gaps).is_empty());
    let healthy = sites_in_caller(&graph, &gaps, "healthy_after_broken");
    assert_eq!(healthy.len(), 1);
    assert!(matches!(
        &healthy[0].target,
        ResolvedCallTarget::ModuleExport { repository_target: Some((f, s)), .. }
            if f == &risky && s == "run"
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
        ResolvedCallTarget::RepositoryFunction { scope, .. } => scope.as_str(),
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

#[test]
fn rust_nested_fn_pattern_shadowing_unrecognized_callees_and_cargo_targets() {
    let root = fixture_dir("rust");
    let review = rel(&root, "crates/app/src/review_findings.rs");
    let main_rs = rel(&root, "crates/app/src/main.rs");
    let bin_tool = rel(&root, "crates/app/src/bin/tool.rs");
    let int_test = rel(&root, "crates/app/tests/integration.rs");
    let risky = rel(&root, "crates/app/src/risky_api.rs");
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );

    let nested_run_sites = sites_in_caller(&graph, &review, "outer_with_nested");
    assert_eq!(nested_run_sites.len(), 1);
    let nested_run_scope = match &nested_run_sites[0].target {
        ResolvedCallTarget::RepositoryFunction { scope, .. }
            if scope.starts_with("outer_with_nested::run#b") =>
        {
            scope.as_str()
        }
        other => panic!("expected outer_with_nested::run#b* target, got {other:?}"),
    };
    assert!(has_call_edge(&graph, &review, "outer_with_nested", &review, nested_run_scope));
    assert!(has_call_edge(&graph, &review, "calls_module_run", &review, "run"));
    assert!(!has_call_edge(&graph, &review, "calls_module_run", &review, nested_run_scope));

    let pats = sites_in_caller(&graph, &review, "pattern_shadowing");
    // if-let Some(run) => Unknown; else => run; while-let => Unknown;
    // match Some(run) => Unknown; match None => run; for => Unknown;
    // struct pattern: run => Unknown, renamed => Unknown, other => other
    assert_eq!(pats.len(), 9);
    assert_eq!(pats[0].target, ResolvedCallTarget::Unknown);
    assert!(matches!(&pats[1].target, ResolvedCallTarget::RepositoryFunction { scope, .. } if scope == "run"));
    assert_eq!(pats[2].target, ResolvedCallTarget::Unknown);
    assert_eq!(pats[3].target, ResolvedCallTarget::Unknown);
    assert!(matches!(&pats[4].target, ResolvedCallTarget::RepositoryFunction { scope, .. } if scope == "run"));
    assert_eq!(pats[5].target, ResolvedCallTarget::Unknown);
    assert_eq!(pats[6].target, ResolvedCallTarget::Unknown);
    assert_eq!(pats[7].target, ResolvedCallTarget::Unknown);
    assert!(matches!(&pats[8].target, ResolvedCallTarget::RepositoryFunction { scope, .. } if scope == "other"));

    let unrec = sites_in_caller(&graph, &review, "unrecognized_callee");
    assert_eq!(unrec.len(), 1);
    assert_eq!(unrec[0].target, ResolvedCallTarget::Unknown);

    assert!(has_call_edge(&graph, &main_rs, "main", &main_rs, "run"));
    assert!(has_call_edge(&graph, &main_rs, "main", &risky, "run"));
    assert!(has_call_edge(&graph, &bin_tool, "main", &bin_tool, "helper"));
    assert!(has_call_edge(&graph, &int_test, "runs_local_crate_helper", &int_test, "test_helper"));
}
