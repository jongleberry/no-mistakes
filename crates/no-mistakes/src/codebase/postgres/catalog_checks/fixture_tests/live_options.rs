use super::*;

#[test]
fn live_options_are_deferred_and_lock_rewrites_warn_without_evidence() {
    let root = root();
    let config = load_v2_config(&root, Some(&root.join("live-options.yml"))).unwrap();
    for rule in &config.rules[..3] {
        let input: RuleInput = rule.try_rule_options().unwrap();
        assert!(input.uses_catalog(&rule.rule, true), "{}", rule.rule);
    }
    let sources = source_store_for_files(&[]);
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        Vec::new(),
        Vec::new(),
        CheckFactPlan::default(),
        None,
        Arc::clone(&sources),
    );
    let result = catalog_checks(CatalogCheckInputs {
        root: &root,
        config: &config,
        facts: &facts,
        files: &[],
        sources: &sources,
        request: CatalogCheckRequest {
            connection_env: None,
            conflicts: None,
            treatment: None,
        },
    })
    .unwrap()
    .unwrap();
    assert!(result.config.rules[3].enabled);
    assert!(result
        .warnings
        .iter()
        .any(|warning| warning.contains("row-security evidence")));
}
