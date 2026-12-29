use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::from_raw_maps;
use no_mistakes_core::codebase::rules::host::GraphRuleRequest;
use no_mistakes_core::codebase::rules::{
    NO_SINGLE_ENQUEUE_IN_LOOP, REQUIRED_ENTRYPOINT_REACHABILITY, UNCONSTRUCTED_ERROR_CLASS,
};
use no_mistakes_core::config::v2::schema::{RuleDef, RuleScope};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_core::test_support::registered::graph_rule_findings_for_test;
use std::collections::HashMap;
use std::path::Path;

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
