use no_mistakes_core::codebase::dependencies::graph::{DepGraph, GraphBuildPlan, NodeId};
use no_mistakes_core::codebase::dependencies::EdgeKind;
use no_mistakes_core::codebase::rules::forbidden_dependencies;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::config::v2::load_v2_config;
use no_mistakes_core::diagnostics::{with_observer, InvocationObserver};
use no_mistakes_core::test_support::{check_json, materialize_saved_fixture};
use std::collections::HashSet;
use std::path::PathBuf;

fn react_fixture(group: &str, case: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases")
        .join(group)
        .join(case)
        .join("fixture")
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
