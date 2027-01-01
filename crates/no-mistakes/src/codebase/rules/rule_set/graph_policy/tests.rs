use super::{GraphPolicyRules, CORE_FALLBACK};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::test_support::from_raw_maps;
use crate::codebase::rules::no_single_enqueue_in_loop::RULE_ID as NO_SINGLE_ENQUEUE;
use crate::config::v2::schema::{RuleDef, RuleScope};
use crate::config::v2::NoMistakesConfig;
use std::collections::HashMap;
use std::path::Path;

#[test]
fn core_fallback_stubs_return_empty_diagnostics_and_safe_defaults() {
    let fallback: &GraphPolicyRules = &CORE_FALLBACK;
    let root = Path::new("/repo");
    let config = NoMistakesConfig::default();
    let rule = RuleDef::default();
    let facts = CheckFactMap::default();
    let graph = from_raw_maps(root.to_path_buf(), HashMap::new(), HashMap::new());
    let mut suppressed = Vec::new();

    assert!((fallback.query_reached_per_item_validate)(&rule, &config).is_ok());
    assert!((CORE_FALLBACK.query_reached_per_item_check)(
        root,
        &config,
        &graph,
        &facts,
        None,
        None,
        &mut suppressed,
    )
    .unwrap()
    .is_empty());

    assert!((CORE_FALLBACK.entrypoint_effect_barrier_validate)(&rule, &config).is_ok());
    assert!((CORE_FALLBACK.entrypoint_effect_barrier_check)(
        root, &config, &graph, &facts, None, None, None,
    )
    .unwrap()
    .is_empty());

    assert!((CORE_FALLBACK.no_single_enqueue_validate)(&rule).is_ok());
    assert!(!(CORE_FALLBACK.no_single_enqueue_demands_analysis)(&config));
    assert!((CORE_FALLBACK.no_single_enqueue_graph_plan)(&config).is_none());
    let mut enqueue_config = NoMistakesConfig::default();
    enqueue_config.rules.push(RuleDef {
        rule: NO_SINGLE_ENQUEUE.to_string(),
        scope: Some(RuleScope::Repository),
        ..RuleDef::default()
    });
    assert!((CORE_FALLBACK.no_single_enqueue_demands_analysis)(
        &enqueue_config
    ));
    assert!(
        (CORE_FALLBACK.no_single_enqueue_graph_plan)(&enqueue_config)
            .expect("fallback plan when configured")
            .calls
    );
    assert!(
        (CORE_FALLBACK.no_single_enqueue_check)(root, &config, Some(&graph), &facts, None)
            .unwrap()
            .is_empty()
    );

    assert!((CORE_FALLBACK.retry_idempotency_validate)(&rule).is_ok());
    let alloc = oxc_allocator::Allocator::default();
    let parsed = oxc_parser::Parser::new(&alloc, "", oxc_span::SourceType::tsx()).parse();
    assert!(
        (CORE_FALLBACK.retry_idempotency_collect_program)("", &parsed.program, None)
            .downcast_ref::<()>()
            .is_some()
    );
    let req = crate::codebase::rules::host::GraphRuleRequest::for_test(root, &config, &facts, None);
    let retry_out = (CORE_FALLBACK.retry_idempotency_check)(&req, None).unwrap();
    assert!(retry_out.findings.is_empty());
    assert!(retry_out.advisories.is_empty());

    assert!((CORE_FALLBACK.unconstructed_error_class_validate)(&rule).is_ok());
    let unconstructed =
        (CORE_FALLBACK.unconstructed_error_class_check)(root, &config, &graph).unwrap();
    assert!(unconstructed.findings.is_empty());
    assert!(unconstructed.advisories.is_empty());

    assert!((CORE_FALLBACK.required_entrypoint_reachability_validate)(&rule).is_ok());
    assert!((CORE_FALLBACK.required_entrypoint_reachability_check)(
        root,
        &config,
        &[],
        &graph,
        None,
        None,
    )
    .unwrap()
    .is_empty());
}
