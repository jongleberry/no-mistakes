use no_mistakes_core::check_runner::run_all_with_evidence;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::check_outcome::{
    check_application_key, CheckFailure, Prerequisite,
};
use no_mistakes_core::codebase::dependencies::graph::{from_raw_maps, DepGraph, GraphBuildPlan};
use no_mistakes_core::codebase::rules::host::GraphRuleRequest;
use no_mistakes_core::codebase::rules::{
    run_check, NO_SINGLE_ENQUEUE_IN_LOOP, REQUIRED_ENTRYPOINT_REACHABILITY,
    UNCONSTRUCTED_ERROR_CLASS,
};
use no_mistakes_core::codebase::ts_resolver::{normalize_path, TsConfig};
use no_mistakes_core::config::v2::load_v2_config;
use no_mistakes_core::config::v2::schema::{RuleDef, RuleScope};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_core::test_support::materialize_saved_fixture;
use no_mistakes_core::test_support::registered::graph_rule_findings_for_test;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

#[test]
fn graph_policy_dispatch_propagates_owned_configuration_errors() {
    for (consumer, options, expected) in [
        (
            UNCONSTRUCTED_ERROR_CLASS,
            "{}",
            "include contains invalid glob",
        ),
        (
            REQUIRED_ENTRYPOINT_REACHABILITY,
            "sourceGlobs: [sources/static.ts]\nentrypoints: [entrypoints/api.ts]",
            "include contains invalid glob",
        ),
        (
            "query-reached-per-item",
            "{}",
            "options.effects must select at least one",
        ),
    ] {
        let mut config = NoMistakesConfig::default();
        config.rules.push(RuleDef {
            rule: consumer.to_string(),
            scope: Some(RuleScope::Repository),
            include: vec!["[".to_string()],
            options: serde_yaml::from_str(options).unwrap(),
            ..Default::default()
        });
        let root = Path::new("/repo");
        let shared = CheckFactMap::default();
        let graph = from_raw_maps(root.to_path_buf(), HashMap::new(), HashMap::new());
        let mut request = GraphRuleRequest::for_test(root, &config, &shared, None);
        request.dependency_graph = Some(&graph);
        let error = graph_rule_findings_for_test(request, None)
            .err()
            .expect("invalid graph policy rule must fail");
        assert!(
            error.to_string().contains(expected),
            "{consumer}: {error:#}"
        );
    }
}

#[test]
fn no_single_enqueue_in_loop_without_a_graph_or_session_fails() {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: NO_SINGLE_ENQUEUE_IN_LOOP.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str("single:\n  - {module: ./widgets, export: enqueueItem}\n")
            .unwrap(),
        ..Default::default()
    });
    let root = Path::new("/repo");
    let shared = CheckFactMap::default();
    let request = GraphRuleRequest::for_test(root, &config, &shared, None);
    let error = graph_rule_findings_for_test(request, None)
        .err()
        .expect("missing graph must fail");
    assert!(
        error.to_string().contains("canonical call graph"),
        "{error:#}"
    );
}

#[test]
fn run_all_keeps_reachability_sources_outside_filesystem_skips() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/check-runner/required-reachability-ignores-filesystem-skip/fixture",
    );
    let config = root.join(".no-mistakes.yml");
    let results = run_all_with_evidence(root, Some(config), None, false, false).unwrap();

    assert!(results.rules.iter().any(|finding| {
        finding.rule == REQUIRED_ENTRYPOINT_REACHABILITY
            && finding.file == "sources/unreachable.ts"
            && finding.message.contains("not runtime-reachable")
    }));
}

#[test]
fn failed_named_graph_prerequisite_skips_only_its_original_application() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/playwright/partial-config-failure"),
    );
    let mut config =
        load_v2_config(&root, Some(&root.join("reachability-prerequisites.yml"))).unwrap();
    config.rules[0].resolved_application_index = Some(7);
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        ..Default::default()
    };
    let graph =
        DepGraph::build_with_plan(&root, &tsconfig, GraphBuildPlan::imports_and_workspace())
            .unwrap();
    let mut shared = CheckFactMap::default();
    shared.files = vec![
        root.join("good/page.tsx"),
        root.join("broken/page.tsx"),
        root.join("tests/good.spec.ts"),
    ];
    let session = AnalysisSession::disabled();
    session.enable_partial_checks();
    session.set_check_prerequisite("codebase.canonical-graph", Prerequisite::Ready(()));
    session.set_check_prerequisite(
        &check_application_key(&config.rules[0], 1),
        Prerequisite::Failed(vec![CheckFailure {
            consumer: REQUIRED_ENTRYPOINT_REACHABILITY.into(),
            file: Some(root.join("playwright.projects.config.ts")),
            property: Some("testDir".into()),
            message: "failed app graph projection".into(),
        }]),
    );
    let mut request = GraphRuleRequest::for_test(&root, &config, &shared, None);
    request.dependency_graph = Some(&graph);
    let output = graph_rule_findings_for_test(request, Some(&session)).unwrap();
    assert_eq!(output.findings.len(), 1, "{:?}", output.findings);
    assert!(output.findings[0].file.ends_with("good/page.tsx"));
    assert!(output.findings[0].message.contains("not runtime-reachable"));
    assert_eq!(session.check_failures().len(), 1);
    assert!(matches!(
        session.check_prerequisite("codebase.canonical-graph"),
        Some(Prerequisite::Ready(()))
    ));
}

#[test]
fn saved_stage_workload_preserves_all_48_exact_findings() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/query-reached-per-item/stage-import-index-workload");
    let fixture = materialize_saved_fixture(&source);
    let findings = run_check(fixture.path(), None, None).unwrap();
    let actual = findings
        .iter()
        .map(|finding| {
            (
                finding.file.as_str(),
                finding.line,
                finding.import.as_deref().unwrap_or_default(),
            )
        })
        .collect::<BTreeSet<_>>();
    let expected = (0..24)
        .flat_map(|stage| {
            [
                ("src/caller.mts", 28 + stage * 4, "stage.run"),
                ("src/caller.mts", 29 + stage * 4, "stage.check"),
            ]
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(actual, expected);
    assert_eq!(findings.len(), 48);
}
