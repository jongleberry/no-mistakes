use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::{
    collect_check_facts_with_graph_files_and_playwright, CheckFactPlan,
};
use no_mistakes_core::codebase::dependencies::graph::{
    ts_fact_plan_and_context_for_plan, CompleteCheckFactGraphBuildRequest, DepGraph,
    GraphBuildPlan, NodeId,
};
use no_mistakes_core::codebase::dependencies::EdgeKind;
use no_mistakes_core::codebase::rules::call_policy::{
    argument_facts_covered, configure_argument_facts,
};
use no_mistakes_core::codebase::rules::forbidden_dependencies;
use no_mistakes_core::codebase::ts_resolver::{normalize_path, TsConfig, TsConfigCatalog};
use no_mistakes_core::codebase::ts_source::discover_files;
use no_mistakes_core::codebase::ts_source::facts::TsFactPlan;
use no_mistakes_core::config::v2::{load_v2_config, NoMistakesConfig};
use no_mistakes_core::diagnostics::{with_observer, InvocationObserver};
use no_mistakes_core::test_support::{check_json, materialize_saved_fixture, rule_fixture_root};
use no_mistakes_rules_graph_policy::forbidden_calls;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

fn react_fixture(group: &str, case: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases")
        .join(group)
        .join(case)
        .join("fixture")
}

fn argument_scope_plan(root: &Path, config: &NoMistakesConfig) -> CheckFactPlan {
    let mut plan = CheckFactPlan {
        graph: ts_fact_plan_and_context_for_plan(
            root,
            GraphBuildPlan {
                calls: true,
                ..Default::default()
            },
        )
        .0,
        ..Default::default()
    };
    configure_argument_facts(root, config, &mut plan);
    plan
}

#[test]
fn scoped_arguments_reduce_actual_collection_and_preserve_findings() {
    let saved = materialize_saved_fixture(&rule_fixture_root("forbidden-calls/argument-scope"));
    let root = saved.path();
    let config = load_v2_config(root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    let files = discover_files(root, &[]);
    let tsconfig = TsConfig {
        dir: root.into(),
        paths_dir: root.into(),
        ..Default::default()
    };
    let catalog = TsConfigCatalog::forced(root, tsconfig.clone(), None);
    let mut plans = [
        argument_scope_plan(root, &config),
        argument_scope_plan(root, &config),
    ];
    plans[1].graph.call_arguments = true;
    let mut reports = Vec::new();
    let mut graph_sites = Vec::new();
    let mut counts = Vec::new();
    for plan in plans {
        let observer = InvocationObserver::new(true);
        let facts = with_observer(Some(observer.clone()), || {
            collect_check_facts_with_graph_files_and_playwright(
                root,
                vec![],
                files.clone(),
                plan,
                None,
            )
        });
        counts.push(observer.snapshot().work["facts.call_arguments.collections"]);
        assert!(argument_facts_covered(root, &config, &facts));
        let empty = &facts.ts.get(&root.join("src/a/empty.mjs")).unwrap().ts;
        assert!(empty
            .module_bindings
            .as_ref()
            .unwrap()
            .call_arguments
            .as_ref()
            .unwrap()
            .is_empty());
        let invalid = &facts.ts.get(&root.join("src/a/invalid.mjs")).unwrap().ts;
        assert!(invalid.parse_error.is_some());
        let graph = DepGraph::build_with_complete_check_facts_and_session(
            CompleteCheckFactGraphBuildRequest {
                root,
                tsconfig: &tsconfig,
                tsconfig_catalog: &catalog,
                plan: GraphBuildPlan {
                    calls: true,
                    ..Default::default()
                },
                files: files.clone(),
                config_path: None,
                facts: &facts,
            },
            AnalysisSession::disabled(),
        )
        .unwrap();
        graph_sites.push(graph.resolved_call_sites().to_vec());
        reports.push(
            forbidden_calls::check_with_graph(
                root,
                &config,
                &graph,
                None,
                None,
                &files,
                Some(&facts),
            )
            .unwrap()
            .findings,
        );
        if !facts.graph_plan().call_arguments {
            assert!(!facts.graph_plan().covers(TsFactPlan {
                call_arguments: true,
                ..Default::default()
            }));
        }
    }
    assert_eq!(counts, [4, 6]);
    assert_eq!(reports[0], reports[1]);
    assert_eq!(graph_sites[0], graph_sites[1]);
    assert_eq!(reports[0].len(), 3, "{:?}", reports[0]);
}

#[test]
fn default_forbidden_dependency_graph_retains_render_edges_and_skips_empty_react_analysis() {
    let saved = materialize_saved_fixture(&react_fixture("react-traits-components", "empty-proof"));
    let root = normalize_path(saved.path());
    let config = load_v2_config(&root, None).unwrap();
    let plan = forbidden_dependencies::try_graph_plan(&config)
        .unwrap()
        .unwrap();
    assert_eq!(plan, GraphBuildPlan::all().without_jsdoc_imports());
    assert!(plan.react);
    let observer = InvocationObserver::new(true);
    let result = with_observer(Some(observer.clone()), || {
        check_json(serde_json::json!({"root": root})).unwrap()
    });
    let result: serde_json::Value = serde_json::from_str(&result).unwrap();
    let findings = result["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{result:#}");
    assert_eq!(findings[0]["rule"], "forbidden-dependencies");
    assert_eq!(findings[0]["file"], "src/Parent.tsx");
    assert_eq!(
        observer.snapshot().work.get("react.detail_passes"),
        Some(&6)
    );
    let tsconfig = no_mistakes_core::codebase::ts_resolver::resolve_tsconfig(None, &root).unwrap();
    let graph = DepGraph::build_with_plan(
        &root,
        &tsconfig,
        GraphBuildPlan {
            imports: true,
            react: true,
            ..Default::default()
        },
    )
    .unwrap();
    let allowed = HashSet::from([EdgeKind::ReactRender]);
    let children = graph.deps_of(
        &[NodeId::file(root.join("src/Parent.tsx"))],
        None,
        Some(&allowed),
    );
    assert!(
        children.iter().any(|entry| {
            entry.node == NodeId::file(root.join("src/Child.tsx"))
                && entry.via.contains(&EdgeKind::ReactRender)
        }),
        "{children:#?}"
    );
}

#[test]
fn import_only_check_keeps_its_finding_without_collecting_react_details() {
    let saved = materialize_saved_fixture(&react_fixture("react-traits-components", "empty-proof"));
    let root = normalize_path(saved.path());
    let config = load_v2_config(&root, Some(&root.join("import-only.yml"))).unwrap();
    let plan = forbidden_dependencies::try_graph_plan(&config)
        .unwrap()
        .unwrap();
    assert!(plan.imports);
    assert!(!plan.react);
    let observer = InvocationObserver::new(true);
    let report = with_observer(Some(observer.clone()), || {
        check_json(serde_json::json!({"root": root, "config": root.join("import-only.yml")}))
            .unwrap()
    });
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{report:#}");
    assert_eq!(findings[0]["rule"], "forbidden-dependencies");
    assert_eq!(findings[0]["file"], "src/Parent.tsx");
    assert_eq!(
        observer
            .snapshot()
            .work
            .get("react.detail_passes")
            .copied()
            .unwrap_or(0),
        0
    );
}

#[test]
fn check_parses_each_playwright_page_object_once() {
    let source = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/playwright-page-objects"),
    );
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();

    no_mistakes_core::ast::begin_parse_count(&root);
    let report = no_mistakes_core::check_runner::run_all_with_evidence(
        root.clone(),
        Some(root.join("boundary.no-mistakes.yml")),
        None,
        false,
        false,
    )
    .unwrap();
    let counts = no_mistakes_core::ast::finish_parse_count(&root);

    let files: Vec<&str> = report.rules.iter().map(|rule| rule.file.as_str()).collect();
    assert_eq!(files, ["e2e/settings.spec.ts"], "{:#?}", report.rules);
    for rel in [
        "e2e/settings.spec.ts",
        "e2e/settings-page.ts",
        "e2e/support/base-page.ts",
        "e2e/support/navigation.ts",
        "e2e/support/test.ts",
        "e2e/support/routes.ts",
        "e2e/support/invoices-page.ts",
    ] {
        assert_eq!(
            counts.get(&root.join(rel)),
            Some(&1),
            "{rel} parse count mismatch: {counts:#?}"
        );
    }
    assert!(counts.values().all(|count| *count == 1), "{counts:#?}");
}

#[test]
fn non_sql_audit_demand_keeps_forbidden_dependencies_finding_without_embedded_sql_walks() {
    let saved = materialize_saved_fixture(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/check-facts/sql-support-scope/fixture"),
    );
    let root = normalize_path(saved.path());
    let observer = InvocationObserver::new(true);
    let report = with_observer(Some(observer.clone()), || {
        check_json(serde_json::json!({"root": root, "config": root.join("no-sql.yml")})).unwrap()
    });
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert_eq!(report["rules"].as_array().unwrap().len(), 1, "{report:#}");
    assert_eq!(report["rules"][0]["rule"], "forbidden-dependencies");
    assert_eq!(
        observer
            .snapshot()
            .work
            .get("postgres.embedded.collections")
            .copied()
            .unwrap_or(0),
        0
    );
}
