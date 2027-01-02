use super::*;

fn native_plan() -> GraphBuildPlan {
    GraphBuildPlan {
        native_calls: true,
        ..Default::default()
    }
}

#[test]
fn rust_target_roots_path_attr_destructured_types_and_ambiguity() {
    let root = fixture_dir("rust");
    let api_test = rel(&root, "crates/app/tests/api.rs");
    let common = rel(&root, "crates/app/tests/common/mod.rs");
    let ext_helper = rel(&root, "crates/app/tests/custom/ext_helper.rs");
    let safe = rel(&root, "crates/app/src/safe_api.rs");
    let ambig = rel(&root, "crates/app/src/ambiguity_and_patterns.rs");
    let graph = build_native_graph(&root, native_plan());

    assert!(has_call_edge(
        &graph,
        &api_test,
        "integration_test",
        &common,
        "setup"
    ));
    assert!(has_call_edge(
        &graph,
        &api_test,
        "integration_test",
        &ext_helper,
        "helper"
    ));
    assert!(has_call_edge(&graph, &common, "setup", &safe, "run"));
    assert!(has_call_edge(&graph, &ext_helper, "helper", &safe, "run"));

    for caller in ["let_destructure", "param_destructure", "closure_destructure"] {
        assert!(
            !has_call_edge(&graph, &ambig, caller, &ambig, "Wrapper::send"),
            "destructured binding in `{caller}` must not receive Wrapper's type"
        );
    }
    assert!(has_call_edge(
        &graph,
        &ambig,
        "whole_value_mut",
        &ambig,
        "Wrapper::send"
    ));

    assert!(
        !has_call_edge(&graph, &ambig, "call_ambiguous_dup", &ambig, "dup_fn"),
        "duplicate Rust declarations must stay Unknown"
    );
    assert!(
        !has_call_edge(&graph, &ambig, "call_ambiguous_dup", &safe, "run"),
        "ambiguous Rust declaration must not fall through to use import"
    );
}

#[test]
fn swift_condition_clauses_else_and_ambiguous_lookups() {
    let root = fixture_dir("swift");
    let cond = rel(
        &root,
        "Packages/DemoPkg/Sources/App/ConditionAndAmbiguity.swift",
    );
    let graph = build_native_graph(&root, native_plan());

    let if_sites = sites_in_caller(&graph, &cond, "conditionIfLet");
    assert_eq!(if_sites.len(), 3, "if let has clause 2, then, and else calls");
    assert_eq!(if_sites[0].target, ResolvedCallTarget::Unknown);
    assert_eq!(if_sites[1].target, ResolvedCallTarget::Unknown);
    assert!(
        matches!(
            &if_sites[2].target,
            ResolvedCallTarget::RepositoryFunction { scope, .. } if scope.as_ref() == "globalCondTarget"
        ),
        "else branch must still resolve to outer globalCondTarget: {:?}",
        if_sites[2].target
    );

    let guard_sites = sites_in_caller(&graph, &cond, "conditionGuardLet");
    assert_eq!(
        guard_sites.len(),
        3,
        "guard let has clause 2, else, and post-guard calls"
    );
    assert_eq!(guard_sites[0].target, ResolvedCallTarget::Unknown);
    assert!(
        matches!(
            &guard_sites[1].target,
            ResolvedCallTarget::RepositoryFunction { scope, .. } if scope.as_ref() == "globalCondTarget"
        ),
        "guard else branch must still resolve to outer globalCondTarget: {:?}",
        guard_sites[1].target
    );
    assert_eq!(guard_sites[2].target, ResolvedCallTarget::Unknown);

    let while_sites = sites_in_caller(&graph, &cond, "conditionWhileLet");
    assert_eq!(while_sites.len(), 2);
    assert!(while_sites
        .iter()
        .all(|s| s.target == ResolvedCallTarget::Unknown));

    let ambig_init_sites = sites_in_caller(&graph, &cond, "callAmbiguousInitsAndScopedImports");
    assert_eq!(ambig_init_sites.len(), 3);
    for site in &ambig_init_sites[..2] {
        assert!(matches!(
            &site.target,
            ResolvedCallTarget::RepositoryFunction { scope, .. } if scope.as_ref() == "MultiInit.init()"
        ));
    }
    assert_eq!(ambig_init_sites[2].target, ResolvedCallTarget::Unknown);
    assert!(has_call_edge(
        &graph,
        &cond,
        "OverloadedRunner.callBareOverloaded",
        &cond,
        "OverloadedRunner.globalOverloadTarget()"
    ));
    assert!(
        !has_call_edge(
            &graph,
            &cond,
            "OverloadedRunner.callBareOverloaded",
            &cond,
            "globalOverloadTarget"
        ),
        "ambiguous member overload must not fall through to global function"
    );
    assert!(has_call_edge(
        &graph,
        &cond,
        "callTypeLookupBranches",
        &cond,
        "PlainRecord"
    ));
    let type_sites = sites_in_caller(&graph, &cond, "callTypeLookupBranches");
    assert_eq!(type_sites.len(), 4);
    assert_eq!(type_sites[1].target, ResolvedCallTarget::Unknown); // MissingRecord()
    assert_eq!(type_sites[2].target, ResolvedCallTarget::Unknown); // DupSameScope()
    assert_eq!(type_sites[3].target, ResolvedCallTarget::Unknown); // SharedRecord(v: 1)

    assert!(has_call_edge(
        &graph,
        &cond,
        "OuterHost.makeNestedShadowed",
        &cond,
        "OuterHost.ShadowedRecord"
    ));
    assert!(
        !has_call_edge(
            &graph,
            &cond,
            "OuterHost.makeNestedShadowed",
            &cond,
            "ShadowedRecord"
        ),
        "nested type must shadow outer ShadowedRecord"
    );
}

#[test]
fn csharp_using_static_and_type_ambiguity_stay_unknown() {
    let root = fixture_dir("dotnet");
    let file = rel(&root, "src/App/StaticAmbiguity.cs");
    let graph = build_native_graph(&root, native_plan());

    assert!(
        !has_call_edge(
            &graph,
            &file,
            "App.StaticAmbiguityCaller.CallStaticAmbiguous",
            &file,
            "App.StaticA.Shared"
        ),
        "ambiguous using static must not pick first matching StaticA.Shared"
    );
    assert!(
        !has_call_edge(
            &graph,
            &file,
            "App.StaticAmbiguityCaller.CallStaticAmbiguous",
            &file,
            "App.StaticB.Shared"
        ),
        "ambiguous using static must not pick StaticB.Shared"
    );
    assert!(has_call_edge(
        &graph,
        &file,
        "App.StaticAmbiguityCaller.CallStaticAmbiguous",
        &file,
        "App.StaticB.OnlyB"
    ));

    let type_sites = sites_in_caller(
        &graph,
        &file,
        "App.StaticAmbiguityCaller.CallTypeAmbiguous",
    );
    assert_eq!(type_sites.len(), 2);
    assert!(
        type_sites
            .iter()
            .all(|s| s.target == ResolvedCallTarget::Unknown),
        "ambiguous using namespaces must stay Unknown: {type_sites:?}"
    );
}
