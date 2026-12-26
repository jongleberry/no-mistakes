use super::super::{GraphBuildPlan, ResolvedCallTarget};
use super::{build_native_graph, fixture_dir, has_call_edge, rel, sites_in_caller};

fn native_plan() -> GraphBuildPlan {
    GraphBuildPlan {
        native_calls: true,
        ..Default::default()
    }
}

#[test]
fn rust_generic_calls_require_a_concrete_receiver() {
    let root = fixture_dir("rust");
    let file = rel(&root, "crates/app/src/call_scopes.rs");
    let graph = build_native_graph(&root, native_plan());

    for target in ["Service::select", "Service::create"] {
        assert!(has_call_edge(
            &graph,
            &file,
            "concrete_receiver",
            &file,
            target
        ));
    }
    let concrete = sites_in_caller(&graph, &file, "concrete_receiver");
    assert!(concrete
        .iter()
        .any(|site| site.source_callee == "value.select::<u8>"));
    assert!(concrete
        .iter()
        .all(|site| site.rust_unresolved_reason().is_none()));

    for (caller, expected) in [("generic_receiver", 2), ("Dispatch::forward", 1)] {
        let sites = sites_in_caller(&graph, &file, caller);
        assert_eq!(sites.len(), expected);
        assert!(sites
            .iter()
            .all(|site| site.target == ResolvedCallTarget::Unknown
                && site.rust_unresolved_reason().is_some()
                && site.target_node.is_none()));
    }
    let result = sites_in_caller(&graph, &file, "generic_result");
    assert_eq!(result.len(), 2);
    assert!(result
        .iter()
        .any(|site| site.source_callee.ends_with(".select::<u8>") && site.target_node.is_none()));
    assert!(has_call_edge(
        &graph,
        &file,
        "generic_result",
        &file,
        "generic_factory"
    ));
}

#[test]
fn rust_call_return_method_honors_nearest_binding() {
    let root = fixture_dir("rust");
    let file = rel(&root, "crates/app/src/call_scopes.rs");
    let graph = build_native_graph(&root, native_plan());

    assert!(
        !has_call_edge(
            &graph,
            &file,
            "direct_call_return_shadowed_by_closure",
            &file,
            "Service::run"
        ),
        "local closure `let make = || Other` must shadow `fn make() -> Service` in `make().run()`"
    );
    let shadowed_sites = sites_in_caller(&graph, &file, "direct_call_return_shadowed_by_closure");
    assert_eq!(shadowed_sites.len(), 2);
    assert!(shadowed_sites
        .iter()
        .all(|s| s.target == ResolvedCallTarget::Unknown));

    assert!(has_call_edge(
        &graph,
        &file,
        "direct_call_return_unshadowed",
        &file,
        "Service::run"
    ));

    assert!(
        !has_call_edge(
            &graph,
            &file,
            "direct_call_return_shadowed_by_param",
            &file,
            "Service::run"
        ),
        "parameter `make` must shadow `fn make() -> Service` in `make().run()`"
    );

    assert!(has_call_edge(
        &graph,
        &file,
        "direct_call_return_shadowed_by_local_fn",
        &file,
        "Other::run"
    ));
    assert!(!has_call_edge(
        &graph,
        &file,
        "direct_call_return_shadowed_by_local_fn",
        &file,
        "Service::run"
    ));
    assert!(
        !has_call_edge(
            &graph,
            &file,
            "direct_call_return_shadowed_by_void_local_fn",
            &file,
            "Service::run"
        ),
        "void local `fn make()` must shadow module `fn make() -> Service`"
    );

    let unrec = sites_in_caller(&graph, &file, "direct_call_return_unrecognized_receiver");
    assert!(unrec
        .iter()
        .any(|s| s.source_callee == "(make)().run" && s.target == ResolvedCallTarget::Unknown));

    assert!(has_call_edge(
        &graph,
        &file,
        "direct_call_return_shadowed_after_call",
        &file,
        "Service::run"
    ));
    assert!(!has_call_edge(
        &graph,
        &file,
        "bound_call_return_shadowed_before_let",
        &file,
        "Service::run"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "bound_call_return_shadowed_after_let",
        &file,
        "Service::run"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "bound_call_return_self_shadowing_init",
        &file,
        "Service::run"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "qualified_call_return_ignores_local_shadow",
        &file,
        "Service::run"
    ));
}

#[test]
fn rust_macro_argument_bindings_use_file_offsets() {
    let root = fixture_dir("rust");
    let file = rel(&root, "crates/app/src/call_scopes.rs");
    let safe = rel(&root, "crates/app/src/safe_api.rs");
    let graph = build_native_graph(&root, native_plan());

    assert!(has_call_edge(
        &graph,
        &file,
        "macro_let_init_same_name",
        &file,
        "helper_fn"
    ));
    assert!(!has_call_edge(
        &graph,
        &file,
        "macro_let_shadows_later_call",
        &file,
        "helper_fn"
    ));

    let both = sites_in_caller(&graph, &file, "macro_let_init_then_shadowed_call");
    assert_eq!(both.len(), 2);
    assert!(matches!(
        &both[0].target,
        ResolvedCallTarget::RepositoryFunction { scope, .. } if scope == "helper_fn"
    ));
    assert_eq!(both[1].target, ResolvedCallTarget::Unknown);

    assert!(has_call_edge(
        &graph,
        &file,
        "macro_matches_guard_let_init",
        &file,
        "helper_fn"
    ));

    let macro_ret = sites_in_caller(&graph, &file, "macro_call_return_bound_and_shadowed");
    assert!(macro_ret.iter().any(|s| {
        s.source_callee == "svc.run"
            && matches!(
                &s.target,
                ResolvedCallTarget::RepositoryFunction { scope, .. } if scope == "Service::run"
            )
    }));
    assert!(macro_ret
        .iter()
        .any(|s| s.source_callee == "make().run" && s.target == ResolvedCallTarget::Unknown));

    assert!(has_call_edge(
        &graph,
        &file,
        "macro_call_return_before_shadow",
        &file,
        "Service::run"
    ));

    let local_fn_sites = sites_in_caller(&graph, &file, "macro_local_fn_decl");
    assert_eq!(local_fn_sites.len(), 1);
    let local_scope = match &local_fn_sites[0].target {
        ResolvedCallTarget::RepositoryFunction { scope, .. } => scope.as_str(),
        other => panic!("expected local_in_macro target, got {other:?}"),
    };
    assert!(has_call_edge(&graph, &file, local_scope, &safe, "run"));

    assert!(has_call_edge(
        &graph,
        &file,
        "macro_nested_let_init",
        &file,
        "helper_fn"
    ));
}
