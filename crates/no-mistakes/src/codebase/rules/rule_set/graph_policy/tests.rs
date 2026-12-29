use super::{GraphPolicyRules, CORE_FALLBACK};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::test_support::from_raw_maps;
use crate::config::v2::schema::RuleDef;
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

    assert!((fallback.entrypoint_effect_barrier_validate)(&rule, &config).is_ok());
    assert!((CORE_FALLBACK.entrypoint_effect_barrier_check)(
        root, &config, &graph, &facts, None, None, None,
    )
    .unwrap()
    .is_empty());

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
