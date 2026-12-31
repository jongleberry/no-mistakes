use super::*;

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
            scope.as_ref()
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
    assert!(matches!(&pats[1].target, ResolvedCallTarget::RepositoryFunction { scope, .. } if scope.as_ref() == "run"));
    assert_eq!(pats[2].target, ResolvedCallTarget::Unknown);
    assert_eq!(pats[3].target, ResolvedCallTarget::Unknown);
    assert!(matches!(&pats[4].target, ResolvedCallTarget::RepositoryFunction { scope, .. } if scope.as_ref() == "run"));
    assert_eq!(pats[5].target, ResolvedCallTarget::Unknown);
    assert_eq!(pats[6].target, ResolvedCallTarget::Unknown);
    assert_eq!(pats[7].target, ResolvedCallTarget::Unknown);
    assert!(matches!(&pats[8].target, ResolvedCallTarget::RepositoryFunction { scope, .. } if scope.as_ref() == "other"));

    let unrec = sites_in_caller(&graph, &review, "unrecognized_callee");
    assert_eq!(unrec.len(), 1);
    assert_eq!(unrec[0].target, ResolvedCallTarget::Unknown);

    assert!(has_call_edge(&graph, &main_rs, "main", &main_rs, "run"));
    assert!(has_call_edge(&graph, &main_rs, "main", &risky, "run"));
    assert!(has_call_edge(&graph, &bin_tool, "main", &bin_tool, "helper"));
    assert!(has_call_edge(&graph, &int_test, "runs_local_crate_helper", &int_test, "test_helper"));
}
