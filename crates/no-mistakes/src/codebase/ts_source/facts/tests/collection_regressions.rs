use super::*;

#[test]
fn queue_factory_context_without_glob_matches_all_paths() {
    let ts = fixture("imports.ts");
    let context = TsFactContext::new(ts.parent().unwrap());

    assert!(context.matches_queue_factory(&ts));
}

#[test]
fn collect_ts_facts_skips_non_indexable_files_and_preserves_read_errors() {
    let ts = fixture("imports.ts");
    let txt = fixture("plain.txt");
    let missing = fixture("missing.ts");
    let facts = collect_ts_facts(&[ts.clone(), txt, missing.clone()], TsFactPlan::imports());

    assert_eq!(facts.len(), 2);
    assert_eq!(facts[&ts].imports.len(), 1);
    assert!(facts[&ts].symbols.is_none());
    assert!(facts[&missing]
        .operational_error
        .as_deref()
        .is_some_and(|error| error.contains("failed to read")));
    assert!(facts[&missing]
        .parse_error
        .as_deref()
        .is_some_and(|error| error.contains("failed to read")));
}

#[test]
fn collect_ts_facts_uses_tsx_parser_and_symbols_when_requested() {
    let tsx = fixture("component.tsx");
    let facts = collect_ts_facts(
        std::slice::from_ref(&tsx),
        TsFactPlan::imports_and_symbols(),
    );

    assert_eq!(facts[&tsx].imports.len(), 1);
    assert!(facts[&tsx].symbols.is_some());
}

#[test]
fn exported_resource_roots_are_collected_only_for_resource_plans() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/resource-impact/exported-member-consumer.ts");
    let imports_and_symbols = collect_ts_facts(
        std::slice::from_ref(&source),
        TsFactPlan::imports_and_symbols(),
    );
    assert!(imports_and_symbols[&source]
        .exported_resource_roots
        .is_empty());
    assert!(imports_and_symbols[&source]
        .exported_resource_scopes
        .is_empty());

    let resources = collect_ts_facts(
        std::slice::from_ref(&source),
        TsFactPlan {
            imports: true,
            function_calls: true,
            resources: true,
            ..TsFactPlan::default()
        },
    );
    assert_eq!(
        resources[&source].exported_resource_roots,
        ["NamedService", "Service", "api", "default", "eagerApi"]
    );
    assert!(resources[&source]
        .exported_resource_scopes
        .iter()
        .any(|scope| scope == "api/nested/load"));
}

#[test]
fn collect_ts_facts_can_skip_import_collection() {
    let ts = fixture("imports.ts");
    let facts = collect_ts_facts(
        std::slice::from_ref(&ts),
        TsFactPlan {
            imports: false,
            symbols: false,
            ..TsFactPlan::default()
        },
    );

    assert!(facts[&ts].imports.is_empty());
    assert!(facts[&ts].symbols.is_none());
}

#[test]
fn collect_file_facts_falls_back_to_ts_source_type_for_unknown_extension() {
    let unknown = fixture("unknown-extension.source");
    let facts = collect_file_facts(&unknown, TsFactPlan::imports(), &TsFactContext::default())
        .expect("unknown extension fixture should still parse as TypeScript");

    assert_eq!(facts.imports.len(), 1);
}

#[path = "../tests_observer.rs"]
mod observer_tests;

#[test]
fn import_graph_facts_only_collect_value_flow_with_consumer_demand() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/import-facts/fixture/shared-destructuring.mts");
    let imports = crate::codebase::dependencies::graph::GraphBuildPlan {
        imports: true,
        ..Default::default()
    }
    .ts_fact_plan();
    assert!(!imports.function_calls);
    assert!(!imports.symbol_references);
    assert!(!imports.value_flow);
    let facts = collect_ts_facts(std::slice::from_ref(&path), imports);
    assert!(facts[&path].value_flow.bindings.is_empty());
    let calls = crate::codebase::dependencies::graph::GraphBuildPlan {
        calls: true,
        ..Default::default()
    }
    .ts_fact_plan();
    assert!(calls.value_flow);
    assert!(!imports.covers(calls));
    let mut combined = imports;
    combined.include(calls);
    assert!(combined.covers(calls));
    let facts = collect_ts_facts(std::slice::from_ref(&path), combined);
    assert_eq!(facts[&path].value_flow.bindings.len(), 128);
    assert!(!TsFactPlan {
        value_flow: true,
        ..Default::default()
    }
    .is_empty());
}

#[test]
fn fact_context_include_adopts_and_preserves_http_client_helpers() {
    let root = fixture("");
    let helper = |module: &str| {
        std::sync::Arc::new(vec![crate::fetch::helpers::HttpClientHelper {
            module: module.to_string(),
            export: "serverApi".to_string(),
            method: "get".to_string(),
            function: false,
            method_argument: None,
            url_argument: 0,
        }])
    };
    let mut first = TsFactContext::new(&root);
    first.http_client_helpers = helper("@app/first");
    let mut second = TsFactContext::new(&root);
    second.http_client_helpers = helper("@app/second");

    let mut context = TsFactContext::new(&root);
    context.include(first);
    assert_eq!(context.http_client_helpers.len(), 1);
    assert_eq!(context.http_client_helpers[0].module, "@app/first");

    context.include(second);
    assert_eq!(context.http_client_helpers.len(), 1);
    assert_eq!(context.http_client_helpers[0].module, "@app/first");
}

#[test]
fn fact_context_include_combines_vitest_diff_files_without_widening_other_requests() {
    let root = fixture("");
    let first = fixture("imports.ts");
    let second = fixture("nested-calls.ts");
    let mut original = TsFactContext::new(&root);
    std::sync::Arc::make_mut(&mut original.vitest_diff_files).insert(first.clone());
    let mut added = TsFactContext::new(&root);
    std::sync::Arc::make_mut(&mut added.vitest_diff_files).insert(second.clone());

    let mut combined = original.clone();
    combined.include(added);
    let collects_bindings = |path: &Path, context: &TsFactContext| {
        collect_file_facts(path, TsFactPlan::imports(), context)
            .unwrap()
            .module_bindings
            .is_some()
    };
    assert!(collects_bindings(&first, &combined));
    assert!(collects_bindings(&second, &combined));
    assert!(!collects_bindings(&second, &original));
    assert!(!collects_bindings(
        &fixture("same-line-effects.ts"),
        &combined
    ));
}

#[test]
#[should_panic(expected = "TsFileFacts::function_calls without requesting")]
fn reading_omitted_function_calls_panics() {
    let ts = fixture("imports.ts");
    let facts = collect_file_facts(&ts, TsFactPlan::imports(), &TsFactContext::default()).unwrap();
    let _ = facts.function_calls();
}

#[test]
#[should_panic(expected = "TsFileFacts::symbol_references without requesting")]
fn reading_omitted_symbol_references_panics() {
    let ts = fixture("imports.ts");
    let facts = collect_file_facts(&ts, TsFactPlan::imports(), &TsFactContext::default()).unwrap();
    let _ = facts.symbol_references();
}

#[test]
fn graph_build_plans_omit_function_calls_and_symbol_references() {
    let all = crate::codebase::dependencies::graph::GraphBuildPlan::all().ts_fact_plan();
    assert!(!all.function_calls);
    assert!(!all.symbol_references);

    let test_impact =
        crate::codebase::dependencies::graph::GraphBuildPlan::test_impact().ts_fact_plan();
    assert!(!test_impact.function_calls);
    assert!(!test_impact.symbol_references);
}

#[test]
fn graph_edges_match_with_and_without_call_facts_on_saved_fixtures() {
    use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, GraphBuildPlan, GraphFiles};
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let plans = [
        ("all", GraphBuildPlan::all()),
        (
            "imports_and_workspace",
            GraphBuildPlan::imports_and_workspace(),
        ),
        (
            "imports_and_mock_boundaries",
            GraphBuildPlan {
                imports: true,
                mock_boundaries: true,
                ..GraphBuildPlan::default()
            },
        ),
        (
            "imports_and_builtin_receivers",
            GraphBuildPlan {
                imports: true,
                builtin_receivers: true,
                ..GraphBuildPlan::default()
            },
        ),
    ];
    for rel in [
        "fixtures/tsconfig/nested-discovery/scan-config-use",
        "fixtures/tsconfig/nested-discovery/scan-config-use-injected",
        "fixtures/test-plan/resource-impact",
        "fixtures/test-plan/abstract-base-import-reachability",
        "fixtures/test-plan/conditional-membership",
        "fixtures/test-plan/conditional-guards",
        "fixtures/runtime-import-sharing",
        "fixtures/test-plan/json-asset-bindings/injected-origin",
        "fixtures/codebase/dependencies/nested-callable-aggregates/fixture",
        "fixtures/codebase/dependencies/bounded-import-closure",
        "fixtures/import-meta-glob",
    ] {
        let root = crate::codebase::ts_resolver::normalize_path(&repo.join(rel));
        let visible = crate::codebase::ts_source::discover_visible_paths(&root);
        let graph_files = GraphFiles::from_files(visible.clone());
        let tsconfig = crate::codebase::ts_resolver::load_tsconfig(&root.join("tsconfig.json"))
            .unwrap_or_else(|_| crate::codebase::ts_resolver::TsConfig::default());
        let collect_edges = |graph: &DepGraph| {
            let mut edges = Vec::new();
            for from in graph.all_files() {
                if let Some(deps) = graph.dependencies_of_node(from) {
                    for (to, kind) in deps {
                        edges.push((from.clone(), to.clone(), *kind));
                    }
                }
            }
            edges.sort();
            edges
        };
        for (plan_name, plan) in plans {
            let mut wide_plan = plan.ts_fact_plan();
            wide_plan.function_calls = true;
            wide_plan.symbol_references = true;
            let mut context = TsFactContext::new(&root);
            context.set_visible_files(visible.clone());
            let wide_facts =
                collect_ts_facts_with_context(graph_files.indexable(), wide_plan, &context);
            let narrow = DepGraph::build_with_plan_files_and_facts(
                &root,
                &tsconfig,
                plan,
                &graph_files,
                None,
            )
            .unwrap();
            let wide = DepGraph::build_with_plan_files_and_facts(
                &root,
                &tsconfig,
                plan,
                &graph_files,
                Some(&wide_facts),
            )
            .unwrap();
            let narrow_edges = collect_edges(&narrow);
            assert_eq!(
                narrow_edges,
                collect_edges(&wide),
                "edge mismatch on {rel} under {plan_name}"
            );
            if rel.ends_with("abstract-base-import-reachability") {
                assert!(
                    narrow_edges.iter().any(|(_, to, kind)| {
                        to.as_file().is_some_and(|p| p.ends_with("dep.ts"))
                            && *kind == EdgeKind::Require
                    }),
                    "expected proven Require edge on {rel} under {plan_name}, got {narrow_edges:?}"
                );
                assert!(
                    narrow_edges.iter().any(|(_, to, kind)| {
                        to.as_file().is_some_and(|p| p.ends_with("dynamic-dep.ts"))
                            && *kind == EdgeKind::DynamicImport
                    }),
                    "expected proven DynamicImport edge on {rel} under {plan_name}, got {narrow_edges:?}"
                );
            }
        }
    }
}

#[test]
fn graph_builder_plans_request_every_call_and_reference_fact_they_read() {
    use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan, GraphFiles};
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let plans = [
        ("default", GraphBuildPlan::default()),
        (
            "imports",
            GraphBuildPlan {
                imports: true,
                ..GraphBuildPlan::default()
            },
        ),
        (
            "route_imports",
            GraphBuildPlan {
                route_imports: true,
                ..GraphBuildPlan::default()
            },
        ),
        (
            "workspace",
            GraphBuildPlan {
                workspace: true,
                ..GraphBuildPlan::default()
            },
        ),
        (
            "assets",
            GraphBuildPlan {
                assets: true,
                ..GraphBuildPlan::default()
            },
        ),
        (
            "resources",
            GraphBuildPlan {
                resources: true,
                ..GraphBuildPlan::default()
            },
        ),
        (
            "symbols",
            GraphBuildPlan {
                symbols: true,
                ..GraphBuildPlan::default()
            },
        ),
        (
            "symbol_import_selectors",
            GraphBuildPlan {
                symbol_import_selectors: true,
                ..GraphBuildPlan::default()
            },
        ),
        (
            "barrel_reexport_selectors",
            GraphBuildPlan {
                imports: true,
                barrel_reexport_selectors: true,
                vitest_barrel_runtime: true,
                ..GraphBuildPlan::default()
            },
        ),
        (
            "calls",
            GraphBuildPlan {
                calls: true,
                ..GraphBuildPlan::default()
            },
        ),
        (
            "extends",
            GraphBuildPlan {
                extends: true,
                ..GraphBuildPlan::default()
            },
        ),
        (
            "mock_boundaries",
            GraphBuildPlan {
                mock_boundaries: true,
                ..GraphBuildPlan::default()
            },
        ),
        (
            "builtin_receivers",
            GraphBuildPlan {
                builtin_receivers: true,
                ..GraphBuildPlan::default()
            },
        ),
        (
            "assertion_owners",
            GraphBuildPlan {
                assertion_owners: true,
                ..GraphBuildPlan::default()
            },
        ),
        (
            "rust_test_plan",
            GraphBuildPlan {
                rust_test_facts: true,
                rust_test_plan: true,
                ..GraphBuildPlan::default()
            },
        ),
        ("all", GraphBuildPlan::all()),
        ("test_impact", GraphBuildPlan::test_impact()),
    ];
    for rel in [
        "fixtures/test-plan/abstract-base-import-reachability",
        "fixtures/test-plan/resource-impact",
        "fixtures/tsconfig/nested-discovery/scan-config-use",
    ] {
        let root = crate::codebase::ts_resolver::normalize_path(&repo.join(rel));
        let visible = crate::codebase::ts_source::discover_visible_paths(&root);
        let graph_files = GraphFiles::from_files(visible);
        let tsconfig = crate::codebase::ts_resolver::load_tsconfig(&root.join("tsconfig.json"))
            .unwrap_or_else(|_| crate::codebase::ts_resolver::TsConfig::default());
        for (plan_name, plan) in plans {
            let built = DepGraph::build_with_plan_files_and_facts(
                &root,
                &tsconfig,
                plan,
                &graph_files,
                None,
            );
            assert!(
                built.is_ok(),
                "graph build failed on {rel} under {plan_name}"
            );
        }
    }
    assert!(!GraphBuildPlan::all().ts_fact_plan().function_calls);
    assert!(!GraphBuildPlan::all().ts_fact_plan().symbol_references);
    assert!(!GraphBuildPlan::test_impact().ts_fact_plan().function_calls);
    assert!(
        !GraphBuildPlan::test_impact()
            .ts_fact_plan()
            .symbol_references
    );
}
