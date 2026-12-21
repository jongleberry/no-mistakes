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
    assert!(
        macro_sites
            .iter()
            .any(|s| s.source_callee == "custom_macro!" && s.target == ResolvedCallTarget::Unknown),
        "custom macro invocation must record an Unknown site"
    );
}
