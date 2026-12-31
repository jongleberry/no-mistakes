use super::super::{GraphBuildPlan, ResolvedCallTarget};
use super::{build_native_graph, fixture_dir, has_call_edge, rel, sites_in_caller};

#[test]
fn swift_shadowing_table_prevents_edges_to_outer_members() {
    let root = fixture_dir("swift");
    let table = rel(&root, "Packages/DemoPkg/Sources/App/ShadowingTable.swift");
    let safe = rel(&root, "Packages/DemoPkg/Sources/SafeKit/SafeApi.swift");
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );
    let methods = [
        "SwiftShadowingTable.shadowClosureTyped",
        "SwiftShadowingTable.shadowClosureUntyped",
        "SwiftShadowingTable.shadowClosureCapture",
        "SwiftShadowingTable.shadowWhileLet",
        "SwiftShadowingTable.shadowCatchExplicit",
        "SwiftShadowingTable.shadowCatchImplicit",
        "SwiftShadowingTable.shadowIfLet",
        "SwiftShadowingTable.shadowGuardLet",
        "SwiftShadowingTable.shadowFor",
        "SwiftShadowingTable.shadowSwitch",
        "SwiftShadowingTable.shadowLocalLet",
        "SwiftShadowingTable.shadowTupleLet",
        "SwiftShadowingTable.shadowMultiLet",
        "SwiftShadowingTable.shadowParam",
    ];
    for method in methods {
        assert!(
            !has_call_edge(&graph, &table, method, &safe, "Client.send"),
            "Swift binding form `{method}` must not resolve to outer SafeKit.Client.send"
        );
    }
}

#[test]
fn csharp_shadowing_table_prevents_edges_to_outer_members() {
    let root = fixture_dir("dotnet");
    let table = rel(&root, "src/App/ShadowingTable.cs");
    let safe = rel(&root, "src/App/SafeApi.cs");
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );
    let methods = [
        "Demo.App.CSharpShadowingTable.ShadowSingleParamLambda",
        "Demo.App.CSharpShadowingTable.ShadowTypedLambda",
        "Demo.App.CSharpShadowingTable.ShadowAnonDelegate",
        "Demo.App.CSharpShadowingTable.ShadowIsPattern",
        "Demo.App.CSharpShadowingTable.ShadowVarPattern",
        "Demo.App.CSharpShadowingTable.ShadowSwitchPattern",
        "Demo.App.CSharpShadowingTable.ShadowOutVar",
        "Demo.App.CSharpShadowingTable.ShadowCatch",
        "Demo.App.CSharpShadowingTable.ShadowDeconstruct",
        "Demo.App.CSharpShadowingTable.ShadowForeachDeconstruct",
        "Demo.App.CSharpShadowingTable.ShadowLinqFrom",
        "Demo.App.CSharpShadowingTable.ShadowLinqLet",
        "Demo.App.CSharpShadowingTable.ShadowLinqJoin",
        "Demo.App.CSharpShadowingTable.ShadowLocalVar",
        "Demo.App.CSharpShadowingTable.ShadowParam",
    ];
    for method in methods {
        assert!(
            !has_call_edge(&graph, &table, method, &safe, "Demo.Safe.Client.Send"),
            "C# binding form `{method}` must not resolve to outer Demo.Safe.Client.Send"
        );
    }
}

#[test]
fn rust_shadowing_table_let_else_trait_defaults_and_macros() {
    let root = fixture_dir("rust");
    let table = rel(&root, "crates/app/src/shadowing_table.rs");
    let review = rel(&root, "crates/app/src/review_findings.rs");
    let safe = rel(&root, "crates/app/src/safe_api.rs");
    let risky = rel(&root, "crates/app/src/risky_api.rs");
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );
    let fns = [
        "shadow_let",
        "shadow_param",
        "shadow_closure",
        "shadow_if_let",
        "shadow_while_let",
        "shadow_match",
        "shadow_for",
        "shadow_struct_pattern",
        "shadow_tuple_pattern",
        "shadow_captured_pattern",
    ];
    for name in fns {
        assert!(
            !has_call_edge(&graph, &table, name, &risky, "run"),
            "Rust binding form `{name}` must not resolve to outer risky_api::run"
        );
    }

    assert!(has_call_edge(&graph, &review, "let_else_cleanup", &risky, "run"));

    assert!(has_call_edge(&graph, &review, "TraitA::reset", &safe, "run"));
    assert!(!has_call_edge(&graph, &review, "TraitA::reset", &risky, "run"));
    assert!(has_call_edge(&graph, &review, "TraitB::reset", &risky, "run"));
    assert!(!has_call_edge(&graph, &review, "TraitB::reset", &safe, "run"));
    assert!(has_call_edge(&graph, &review, "calls_free_reset", &review, "reset"));
    assert!(!has_call_edge(&graph, &review, "calls_free_reset", &review, "TraitA::reset"));
    assert!(!has_call_edge(&graph, &review, "calls_free_reset", &review, "TraitB::reset"));

    assert!(has_call_edge(&graph, &review, "macro_calls", &safe, "run"));
    assert!(has_call_edge(&graph, &review, "macro_calls", &risky, "run"));
    let macro_sites = sites_in_caller(&graph, &review, "macro_calls");
    assert_eq!(macro_sites.len(), 6);
    assert!(
        macro_sites.iter().any(|s| {
            s.line == 76
                && matches!(
                    &s.target,
                    ResolvedCallTarget::ModuleExport {
                        repository_target: Some(repo_target),
                        ..
                    } if repo_target.0.as_ref() == risky.as_path() && repo_target.1.as_ref() == "run"
                )
        }),
        "matches! guard call must resolve to risky_api::run on line 76: {macro_sites:?}"
    );
    assert!(
        macro_sites
            .iter()
            .any(|s| s.source_callee == std::sync::Arc::from("custom_macro!") && s.target == ResolvedCallTarget::Unknown),
        "custom macro invocation must record an Unknown site"
    );

    let ambig = rel(&root, "crates/app/src/ambiguity_and_patterns.rs");
    let sibling_sites = sites_in_caller(&graph, &ambig, "sibling_block_local_fns");
    assert_eq!(sibling_sites.len(), 2);
    let scopes: Vec<&str> = sibling_sites
        .iter()
        .map(|s| match &s.target {
            ResolvedCallTarget::RepositoryFunction { scope, .. } => scope.as_ref(),
            other => panic!("expected local fn target, got {other:?}"),
        })
        .collect();
    assert_ne!(scopes[0], scopes[1], "sibling block local fns must have distinct scopes");
    assert!(has_call_edge(&graph, &ambig, scopes[0], &safe, "run"));
    assert!(!has_call_edge(&graph, &ambig, scopes[0], &risky, "run"));
    assert!(has_call_edge(&graph, &ambig, scopes[1], &risky, "run"));
    assert!(!has_call_edge(&graph, &ambig, scopes[1], &safe, "run"));
}

#[test]
fn swift_import_visibility_respects_imports_scoped_imports_and_reexports() {
    let root = fixture_dir("swift");
    let vis = rel(&root, "Packages/DemoPkg/Sources/App/ImportVisibility.swift");
    let no_imp = rel(&root, "Packages/DemoPkg/Sources/App/NoImports.swift");
    let safe = rel(&root, "Packages/DemoPkg/Sources/SafeKit/SafeApi.swift");
    let risky = rel(&root, "Packages/DemoPkg/Sources/RiskyKit/RiskyApi.swift");
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );

    let vis_sites = sites_in_caller(&graph, &vis, "importVisibilityCalls");
    assert_eq!(vis_sites.len(), 4);
    assert!(has_call_edge(&graph, &vis, "importVisibilityCalls", &safe, "SharedRecord"));
    assert!(has_call_edge(&graph, &vis, "importVisibilityCalls", &risky, "run"));
    assert!(!has_call_edge(&graph, &vis, "importVisibilityCalls", &risky, "Client.init"));
    assert_eq!(vis_sites[3].target, ResolvedCallTarget::Unknown);

    let no_imp_sites = sites_in_caller(&graph, &no_imp, "noImportsCalls");
    assert_eq!(no_imp_sites.len(), 2);
    assert!(no_imp_sites
        .iter()
        .all(|s| s.target == ResolvedCallTarget::Unknown));
}
