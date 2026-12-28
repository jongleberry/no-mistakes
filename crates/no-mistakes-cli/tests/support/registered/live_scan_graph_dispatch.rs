use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::{collect_check_facts, CheckFactMap, CheckFactPlan};
use no_mistakes_core::codebase::check_outcome::{
    check_application_key, CheckFailure, Prerequisite,
};
use no_mistakes_core::codebase::dependencies::graph::{from_raw_maps, DepGraph, GraphBuildPlan};
use no_mistakes_core::codebase::rules::host::GraphRuleRequest;
use no_mistakes_core::codebase::rules::source_store_for_files;
use no_mistakes_core::codebase::ts_resolver::{normalize_path, TsConfig};
use no_mistakes_core::codebase::ts_source::facts::TsFactPlan;
use no_mistakes_core::config::v2::load_v2_config;
use no_mistakes_core::config::v2::schema::{RuleDef, RuleScope};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_core::diagnostics::{with_observer, InvocationObserver};
use no_mistakes_core::test_support::registered::graph_rule_findings_for_test;
use std::collections::HashMap;
use std::path::Path;

const LIVE: &str = "test-no-live-repository-scan";
const QUERY: &str = "query-reached-per-item";

fn pool(threads: usize) -> rayon::ThreadPool {
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .unwrap()
}

#[test]
fn live_scan_graph_dispatch_propagates_owned_configuration_errors() {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: LIVE.to_string(),
        scope: Some(RuleScope::Repository),
        include: vec!["[".to_string()],
        options: serde_yaml::from_str("fixtureDirs: ['a/b']").unwrap(),
        ..Default::default()
    });
    let root = Path::new("/repo");
    let shared = CheckFactMap::default();
    let graph = from_raw_maps(root.to_path_buf(), HashMap::new(), HashMap::new());
    let mut request = GraphRuleRequest::for_test(root, &config, &shared, None);
    request.dependency_graph = Some(&graph);
    let error = graph_rule_findings_for_test(request, None)
        .err()
        .expect("invalid live-scan graph rule must fail");
    assert!(
        error
            .to_string()
            .contains("fixtureDirs must list path segments"),
        "{LIVE}: {error:#}"
    );
}

#[test]
fn serial_and_parallel_live_scan_graph_dispatch_preserve_order_and_prerequisites() {
    let root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/parallel-graph-consumers"),
    );
    let config = load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    let files = vec![root.join("scan.ts")];
    let sources = source_store_for_files(&files);
    let facts = collect_check_facts(
        &root,
        files,
        CheckFactPlan {
            graph: TsFactPlan {
                imports: true,
                module_bindings: true,
                function_calls: true,
                call_arguments: true,
                per_item_calls: true,
                value_flow: true,
                query_chunk_proofs: true,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        ..Default::default()
    };
    let graph = DepGraph::build_with_plan(
        &root,
        &tsconfig,
        GraphBuildPlan {
            calls: true,
            imports: true,
            effect_selectors: true,
            value_import_selectors: true,
            ..Default::default()
        },
    )
    .unwrap();
    let mut request = GraphRuleRequest::for_test(&root, &config, &facts, None);
    request.dependency_graph = Some(&graph);
    request.sources = Some(&sources);
    let session = AnalysisSession::disabled();
    session.enable_partial_checks();
    let run = |expected_pairs| {
        let observer = InvocationObserver::new(true);
        let output = with_observer(Some(observer.clone()), || {
            graph_rule_findings_for_test(request, Some(&session)).unwrap()
        });
        let work = observer.snapshot().work;
        assert_eq!(
            work.get("graph.parallel_consumer_pairs")
                .copied()
                .unwrap_or_default(),
            expected_pairs
        );
        output
    };
    let serial = pool(1).install(|| run(0));
    pool(2).install(|| {
        let actual = run(1);
        assert_eq!(actual.findings, serial.findings);
        assert_eq!(actual.advisories, serial.advisories);
        assert!(actual.findings.len() >= 2, "{:?}", actual.findings);
        assert_eq!(actual.findings[0].rule, LIVE);
        assert!(actual.findings[1..]
            .iter()
            .all(|finding| finding.rule == QUERY));
        assert!(session.check_failures().is_empty());
        session.set_check_prerequisite(
            &check_application_key(&config.rules[1], 1),
            Prerequisite::Failed(vec![CheckFailure::new(QUERY, "failed application")]),
        );
        assert_eq!(run(0).findings, serial.findings[..1]);
    });
}
