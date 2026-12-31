use super::super::{GraphBuildPlan, ResolvedCallTarget};
use super::{build_native_graph, fixture_dir, has_call_edge, rel, sites_in_caller};

fn native_plan() -> GraphBuildPlan {
    GraphBuildPlan {
        native_calls: true,
        ..Default::default()
    }
}

#[test]
fn swift_sibling_and_nested_local_functions_have_distinct_identities() {
    let root = fixture_dir("swift");
    let file = rel(&root, "Packages/DemoPkg/Sources/App/LocalFnScopes.swift");
    let safe = rel(&root, "Packages/DemoPkg/Sources/SafeKit/SafeApi.swift");
    let risky = rel(&root, "Packages/DemoPkg/Sources/RiskyKit/RiskyApi.swift");
    let graph = build_native_graph(&root, native_plan());

    for caller in [
        "siblingIfElseLocalFns",
        "siblingSwitchLocalFns",
        "siblingDoCatchLocalFns",
    ] {
        let sites = sites_in_caller(&graph, &file, caller);
        assert_eq!(sites.len(), 2, "{caller} must record both helper() calls");
        let scopes: Vec<&str> = sites
            .iter()
            .map(|s| match &s.target {
                ResolvedCallTarget::RepositoryFunction { scope, .. } => scope.as_ref(),
                other => panic!("expected local helper target in {caller}, got {other:?}"),
            })
            .collect();
        assert_ne!(scopes[0], scopes[1], "{caller} sibling local fns must stay distinct");
        assert!(has_call_edge(&graph, &file, scopes[0], &safe, "run"));
        assert!(!has_call_edge(&graph, &file, scopes[0], &risky, "run"));
        assert!(has_call_edge(&graph, &file, scopes[1], &risky, "run"));
        assert!(!has_call_edge(&graph, &file, scopes[1], &safe, "run"));
    }

    let nested_sites = sites_in_caller(&graph, &file, "nestedSiblingLocalFns");
    assert_eq!(nested_sites.len(), 2);
    let outer_scopes: Vec<&str> = nested_sites
        .iter()
        .map(|s| match &s.target {
            ResolvedCallTarget::RepositoryFunction { scope, .. } => scope.as_ref(),
            other => panic!("expected local outer target, got {other:?}"),
        })
        .collect();
    assert_ne!(outer_scopes[0], outer_scopes[1]);
    let leaf0 = sites_in_caller(&graph, &file, outer_scopes[0]);
    let leaf1 = sites_in_caller(&graph, &file, outer_scopes[1]);
    assert_eq!(leaf0.len(), 1);
    assert_eq!(leaf1.len(), 1);
    let leaf0_scope = match &leaf0[0].target {
        ResolvedCallTarget::RepositoryFunction { scope, .. } => scope.as_ref(),
        other => panic!("expected leaf0 target, got {other:?}"),
    };
    let leaf1_scope = match &leaf1[0].target {
        ResolvedCallTarget::RepositoryFunction { scope, .. } => scope.as_ref(),
        other => panic!("expected leaf1 target, got {other:?}"),
    };
    assert_ne!(leaf0_scope, leaf1_scope);
    assert!(has_call_edge(&graph, &file, leaf0_scope, &safe, "run"));
    assert!(!has_call_edge(&graph, &file, leaf0_scope, &risky, "run"));
    assert!(has_call_edge(&graph, &file, leaf1_scope, &risky, "run"));
    assert!(!has_call_edge(&graph, &file, leaf1_scope, &safe, "run"));

    let shadowed_sites = sites_in_caller(&graph, &file, "shadowedOuterLocalFn");
    assert_eq!(shadowed_sites.len(), 2);
    let inner_scope = match &shadowed_sites[0].target {
        ResolvedCallTarget::RepositoryFunction { scope, .. } => scope.as_ref(),
        other => panic!("expected inner helper target, got {other:?}"),
    };
    let outer_scope = match &shadowed_sites[1].target {
        ResolvedCallTarget::RepositoryFunction { scope, .. } => scope.as_ref(),
        other => panic!("expected outer helper target, got {other:?}"),
    };
    assert_ne!(inner_scope, outer_scope);
    assert!(has_call_edge(&graph, &file, inner_scope, &risky, "run"));
    assert!(!has_call_edge(&graph, &file, inner_scope, &safe, "run"));
    assert!(has_call_edge(&graph, &file, outer_scope, &safe, "run"));
    assert!(!has_call_edge(&graph, &file, outer_scope, &risky, "run"));

    let overloaded = sites_in_caller(&graph, &file, "overloadedSameBlockLocalFns");
    assert_eq!(overloaded.len(), 1);
    assert_eq!(overloaded[0].target, ResolvedCallTarget::Unknown);

    let method_sites = sites_in_caller(&graph, &file, "ScopedMethodHost.runBranches");
    assert_eq!(method_sites.len(), 2);
    let local_branch_scope = match &method_sites[0].target {
        ResolvedCallTarget::RepositoryFunction { scope, .. } => scope.as_ref(),
        other => panic!("expected method-local helper target, got {other:?}"),
    };
    assert!(local_branch_scope.starts_with("ScopedMethodHost.runBranches.helper#b"));
    assert!(has_call_edge(&graph, &file, local_branch_scope, &risky, "run"));
    assert!(!has_call_edge(&graph, &file, local_branch_scope, &safe, "run"));
    assert!(matches!(
        &method_sites[1].target,
        ResolvedCallTarget::RepositoryFunction { scope, .. } if scope.as_ref() == "ScopedMethodHost.helper"
    ));
}
