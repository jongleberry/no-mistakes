use crate::codebase::check_outcome::{CheckFailure, Prerequisite};
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::codebase::rules::{
    collect_rate_limit, host::GraphRuleRequest, queue_rate_limit_error_delay,
};
use std::path::Path;
#[test]
fn rate_limit_delay_collect_handles_missing_graph_sessions_and_invalid_filters() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/queue-rate-limit-error-delay/glide-mq-worker-rate-limit/fixture"),
    );
    let mut bad_filter_cfg: crate::config::v2::NoMistakesConfig = serde_yaml::from_str(
        "version: 2\nrules:\n  - rule: queue-rate-limit-error-delay\n    scope: repository\n    include: ['[']\n    options:\n      targets:\n        - module: glide-mq\n          export: Worker.RateLimitError\n          instanceDelayProperty: delayMs\n",
    )
    .unwrap();
    let mut shared = crate::codebase::check_facts::CheckFactMap::default();
    shared.files.push(root.join("src/invalid.ts"));
    fn req<'a>(
        root: &'a Path,
        shared: &'a crate::codebase::check_facts::CheckFactMap,
        config: &'a crate::config::v2::NoMistakesConfig,
        dependency_graph: Option<&'a DepGraph>,
    ) -> GraphRuleRequest<'a> {
        let mut request = GraphRuleRequest::for_test(root, config, shared, None);
        request.dependency_graph = dependency_graph;
        request
    }

    let unready = crate::codebase::analysis_session::AnalysisSession::disabled();
    unready.enable_partial_checks();
    unready.set_check_prerequisite(
        "codebase.canonical-graph",
        Prerequisite::Failed(vec![CheckFailure {
            consumer: queue_rate_limit_error_delay::RULE_ID.into(),
            file: None,
            property: None,
            message: "canonical graph unavailable".into(),
        }]),
    );
    let mut findings = Vec::new();
    let mut advisories = Vec::new();
    collect_rate_limit(
        &req(&root, &shared, &bad_filter_cfg, None),
        Some(&unready),
        &mut findings,
        &mut advisories,
    )
    .unwrap();
    assert!(findings.is_empty());

    assert!(collect_rate_limit(
        &req(&root, &shared, &bad_filter_cfg, None),
        None,
        &mut findings,
        &mut advisories,
    )
    .is_err());

    let partial = crate::codebase::analysis_session::AnalysisSession::disabled();
    partial.enable_partial_checks();
    collect_rate_limit(
        &req(&root, &shared, &bad_filter_cfg, None),
        Some(&partial),
        &mut findings,
        &mut advisories,
    )
    .unwrap();
    assert!(!partial.check_failures().is_empty());

    let tsconfig = crate::codebase::ts_resolver::TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        ..Default::default()
    };
    let graph = DepGraph::build_with_plan(
        &root,
        &tsconfig,
        GraphBuildPlan {
            calls: true,
            ..GraphBuildPlan::default()
        },
    )
    .unwrap();
    assert!(collect_rate_limit(
        &req(&root, &shared, &bad_filter_cfg, Some(&graph)),
        None,
        &mut findings,
        &mut advisories,
    )
    .is_err());

    let plain = crate::codebase::analysis_session::AnalysisSession::disabled();
    assert!(collect_rate_limit(
        &req(&root, &shared, &bad_filter_cfg, Some(&graph)),
        Some(&plain),
        &mut findings,
        &mut advisories,
    )
    .is_err());

    bad_filter_cfg.rules[0].include.clear();
    collect_rate_limit(
        &req(&root, &shared, &bad_filter_cfg, Some(&graph)),
        None,
        &mut findings,
        &mut advisories,
    )
    .unwrap();
    assert!(findings.is_empty());
}
