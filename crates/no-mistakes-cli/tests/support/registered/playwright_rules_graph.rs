use no_mistakes::codebase::analysis_session::AnalysisSession;
use no_mistakes::codebase::check_facts::{
    collect_check_facts_with_graph_files_and_playwright, CheckFactMap, CheckFactPlan,
};
use no_mistakes::codebase::dependencies::graph::{
    ts_fact_plan_and_context_for_plan_with_config, CompleteCheckFactGraphBuildRequest, DepGraph,
    EdgeKind, GraphFiles, NodeId, TsFactLookup,
};
use no_mistakes::codebase::ts_resolver::{normalize_path, TsConfig, TsConfigCatalog};
use no_mistakes::codebase::ts_source::VisiblePathSnapshot;
use no_mistakes::config::v2::schema::{RuleDef, RuleScope, RuleTestTargets, StringOrList};
use no_mistakes::config::v2::{load_v2_config, NoMistakesConfig};
use no_mistakes::playwright::analysis::pipeline_selectors::test_support::{
    analyze_selectors_with_policy, analyze_selectors_with_policy_and_facts,
    analyze_selectors_with_policy_and_graph, analyze_selectors_with_policy_facts_and_graph,
};
use no_mistakes::playwright::analysis::types::{Edge, UniqueSelectorPolicy};
use no_mistakes::playwright::playwright_tests::TestPolicy;
use no_mistakes::playwright::rules::{
    check, check_with_facts_outcome, fact_plan_for_consumers, PlaywrightFactConsumers,
    PLAYWRIGHT_COVERAGE,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn staged_root() -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/codebase/staged-playwright/fixture"),
    )
}

fn graph_fixture(name: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name)
            .join("fixture"),
    )
}

fn test_case_fixture(parts: &[&str]) -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases");
    if parts.len() >= 2 {
        path.push(parts[0]);
        path.push(parts[1]);
        path.push("fixture");
        path.extend(&parts[2..]);
    } else {
        path.extend(parts);
    }
    normalize_path(&path)
}

#[test]
fn graph_all_projects_and_rule_a_reuse_exact_complete_variants() {
    let root = staged_root();
    let mut config = load_v2_config(&root, None).unwrap();
    config
        .rules
        .retain(|rule| rule.tests.playwright.iter().any(|project| project == "a"));
    let playwright = fact_plan_for_consumers(
        &root,
        None,
        &config,
        PlaywrightFactConsumers {
            graph_selectors: true,
            graph_routes: false,
        },
        None,
    )
    .unwrap()
    .unwrap();
    let graph_files = vec![
        root.join("tests/multi.spec.ts"),
        root.join("graph/b-only.tsx"),
    ];
    let facts = collect_check_facts_with_graph_files_and_playwright(
        &root,
        Vec::new(),
        graph_files.clone(),
        CheckFactPlan::default(),
        Some(playwright),
    );

    assert_rule_a_parity(&root, &config, &facts);
    assert_graph_union_parity(&root, &graph_files, &facts);
}

fn assert_rule_a_parity(root: &Path, config: &NoMistakesConfig, facts: &CheckFactMap) {
    let standalone = check(root, None, config).unwrap();
    let cached = check_with_facts_outcome(root, None, config, facts, &AnalysisSession::disabled())
        .unwrap()
        .findings;
    assert_eq!(cached, standalone);

    let snapshot = VisiblePathSnapshot::new(root);
    let settings = no_mistakes::playwright::config::load_settings_from_visible(
        root,
        None,
        &[],
        Some("a".to_string()),
        None,
        &snapshot,
    )
    .unwrap();
    let standalone = analyze_selectors_with_policy(
        root,
        &settings,
        TestPolicy::default(),
        UniqueSelectorPolicy::default(),
    )
    .unwrap();
    let cached = analyze_selectors_with_policy_and_facts(
        root,
        &settings,
        TestPolicy::default(),
        UniqueSelectorPolicy::default(),
        facts,
    )
    .unwrap();
    assert!(cached.edges.edges == standalone.edges.edges);
    assert!(!cached.edges.edges.iter().any(is_b_only_selector));
}

fn assert_graph_union_parity(root: &Path, graph_files: &[PathBuf], facts: &CheckFactMap) {
    let snapshot = VisiblePathSnapshot::new(root);
    let settings = no_mistakes::playwright::config::load_settings_from_visible(
        root,
        None,
        &[],
        None,
        None,
        &snapshot,
    )
    .unwrap();
    let standalone = analyze_selectors_with_policy_and_graph(
        root,
        &settings,
        TestPolicy::default(),
        UniqueSelectorPolicy::default(),
        None,
        graph_files,
    )
    .unwrap();
    let cached = analyze_selectors_with_policy_facts_and_graph(
        root,
        &settings,
        TestPolicy::default(),
        UniqueSelectorPolicy::default(),
        facts,
        None,
        graph_files,
    )
    .unwrap();

    assert!(cached.edges.edges == standalone.edges.edges);
    assert!(
        cached.edges.edges.iter().any(is_b_only_selector),
        "missing B-only edge: {}",
        serde_json::to_string(&cached.edges.edges).unwrap()
    );
}

fn is_b_only_selector(edge: &Edge) -> bool {
    matches!(
        edge,
        Edge::Selector {
            app_file,
            attribute,
            value,
            ..
        } if app_file.as_str() == "graph/b-only.tsx"
            && attribute == "data-b"
            && value == "only-b"
    )
}

#[test]
fn playwright_route_edges_borrow_cached_occurrences_across_repeated_analysis() {
    let root = graph_fixture("playwright-route-edges-v2");
    let test_file = root.join("tests/e2e/home.spec.ts");
    let page = root.join("web/app/page.tsx");
    let all_files = vec![
        test_file.clone(),
        page.clone(),
        root.join("web/app/layout.tsx"),
        root.join("playwright.config.mts"),
        root.join(".no-mistakes.yml"),
    ];
    let config = load_v2_config(&root, None).unwrap();
    let playwright = fact_plan_for_consumers(
        &root,
        None,
        &config,
        PlaywrightFactConsumers {
            graph_selectors: false,
            graph_routes: true,
        },
        None,
    )
    .unwrap()
    .unwrap();
    let facts = collect_check_facts_with_graph_files_and_playwright(
        &root,
        Vec::new(),
        all_files.clone(),
        CheckFactPlan::default(),
        Some(playwright),
    );
    let occurrences = facts
        .get_playwright_facts(&test_file)
        .expect("cached Playwright occurrences")
        .all()
        .pop()
        .expect("cached Playwright variant");

    let snapshot = VisiblePathSnapshot::new(&root);
    let tsconfig = TsConfig::default();
    let session = AnalysisSession::disabled();
    let collect = || {
        no_mistakes_core::playwright::graph::collect_playwright_route_edges_from_snapshot(
            &root,
            None,
            &all_files,
            Some(&facts),
            (&snapshot, &tsconfig, None),
            Default::default(),
            session.interner(),
        )
        .edges
    };
    let first = collect();
    let second = collect();

    assert_eq!(Arc::strong_count(&occurrences.common), 2);
    assert_eq!(Arc::strong_count(&occurrences.variant), 2);
    assert_eq!(first, second);
    assert!(first.contains(&(
        NodeId::file(test_file),
        NodeId::file(page),
        EdgeKind::RouteTest
    )));
}

#[test]
fn playwright_fact_plan_covers_graph_consumers_without_rule_selections() {
    let root = graph_fixture("playwright-route-edges-v2");
    let plan = fact_plan_for_consumers(
        &root,
        None,
        &NoMistakesConfig::default(),
        PlaywrightFactConsumers {
            graph_selectors: true,
            graph_routes: true,
        },
        None,
    )
    .unwrap();
    assert!(plan.is_some());
}

#[test]
fn playwright_fact_plan_for_consumers_surfaces_targeted_config_errors() {
    let root = test_case_fixture(&["playwright-configs", "multi-config"]);
    let mut config = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: PLAYWRIGHT_COVERAGE.to_string(),
            scope: Some(RuleScope::Repository),
            tests: RuleTestTargets {
                playwright: vec!["missing".to_string()],
                ..RuleTestTargets::default()
            },
            ..RuleDef::default()
        }],
        ..NoMistakesConfig::default()
    };
    config.tests.playwright.configs = Some(StringOrList::Many(vec![
        "playwright.config.mts".to_string(),
        "playwright.storybook.config.mts".to_string(),
    ]));
    let error = match fact_plan_for_consumers(
        &root,
        None,
        &config,
        PlaywrightFactConsumers::default(),
        None,
    ) {
        Ok(_) => panic!("expected targeted Playwright config validation error"),
        Err(error) => error,
    };
    assert!(error
        .to_string()
        .contains("no Playwright config found with name missing"));
}

#[test]
fn playwright_graph_consumers_do_not_reread_cached_parse_errors() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/codebase/forbidden-playwright-cached-error/fixture"),
    );
    for (config_name, test_name, selector_consumer) in [
        ("route.no-mistakes.yml", "route.spec.ts", false),
        ("selector.no-mistakes.yml", "selector.spec.ts", true),
    ] {
        let config_path = root.join(config_name);
        let config = load_v2_config(&root, Some(&config_path)).unwrap();
        let graph_plan =
            no_mistakes_core::codebase::rules::forbidden_dependencies::graph_plan(&config)
                .expect("forbidden graph plan");
        let (fact_plan, fact_context) =
            ts_fact_plan_and_context_for_plan_with_config(&root, graph_plan, Some(&config_path));
        let graph_files = GraphFiles::discover(&root).all().to_vec();
        let playwright = fact_plan_for_consumers(
            &root,
            Some(&config_path),
            &config,
            PlaywrightFactConsumers {
                graph_selectors: graph_plan.playwright_selectors,
                graph_routes: graph_plan.playwright_routes,
            },
            None,
        )
        .unwrap();
        let mut shared = collect_check_facts_with_graph_files_and_playwright(
            &root,
            graph_files.clone(),
            graph_files,
            CheckFactPlan {
                graph: fact_plan,
                graph_context: fact_context,
                ..Default::default()
            },
            playwright,
        );
        let test_file = root.join("tests/e2e").join(test_name);
        let cached = Arc::get_mut(shared.ts.get_mut(&test_file).expect("planned test facts"))
            .expect("test owns the only fact reference");
        cached.playwright = None;
        // Disk deliberately disagrees with this cached error: a reread would create a finding.
        cached.parse_error = Some("cached Playwright parse error".to_string());
        shared.stats.parse_errors += 1;

        let standalone =
            no_mistakes_core::codebase::rules::forbidden_dependencies::check_with_config(
                &root,
                &config,
                Some(&config_path),
                None,
            )
            .unwrap();
        assert!(!standalone.is_empty(), "fixture must expose a reread");

        let tsconfig = TsConfig {
            dir: root.clone(),
            paths_dir: root.clone(),
            ..Default::default()
        };
        let catalog = TsConfigCatalog::forced(&root, tsconfig.clone(), None);
        let graph = DepGraph::build_with_complete_check_facts_and_session(
            CompleteCheckFactGraphBuildRequest {
                root: &root,
                tsconfig: &tsconfig,
                tsconfig_catalog: &catalog,
                plan: graph_plan,
                files: shared.graph_file_universe().to_vec(),
                config_path: Some(&config_path),
                facts: &shared,
            },
            AnalysisSession::disabled(),
        )
        .unwrap();
        let findings = no_mistakes_core::codebase::rules::forbidden_dependencies::check_with_prepared_facts_and_graph(
            &root,
            &config,
            no_mistakes_core::codebase::rules::forbidden_dependencies::PreparedConfig {
                path: Some(&config_path),
                sources: None,
                session: None,
            },
            &shared,
            None,
            None,
            &graph,
        )
        .unwrap();

        assert!(
            findings.is_empty(),
            "cached error must suppress disk reread"
        );
        if selector_consumer {
            assert_eq!(shared.app_selector_occurrences_cache.len(), 1);
        } else {
            assert_eq!(shared.playwright_routes_cache.len(), 1);
        }
    }
}
