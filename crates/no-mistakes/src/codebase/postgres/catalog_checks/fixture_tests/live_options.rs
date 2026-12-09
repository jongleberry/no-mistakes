use super::*;

#[test]
fn live_options_are_deferred_and_lock_rewrites_warn_without_evidence() {
    let root = root();
    let config = load_v2_config(&root, Some(&fixture("live-options.yml"))).unwrap();
    for rule in &config.rules[..3] {
        let input: RuleInput = rule.try_rule_options().unwrap();
        assert!(input.uses_catalog(&rule.rule, true, false), "{}", rule.rule);
    }
    let views = &config.rules[5];
    let input: RuleInput = views.try_rule_options().unwrap();
    assert!(input.uses_catalog(&views.rule, true, false));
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

#[test]
fn grouping_with_migration_scope_is_prepared_without_saved_catalog() {
    let root = root();
    let config = load_v2_config(&root, Some(&fixture("live-options.yml"))).unwrap();
    let rule = &config.rules[4];
    let input: RuleInput = rule.try_rule_options().unwrap();
    let migrations = super::super::has_migration_scope(&config, rule);
    assert!(migrations);
    for live in [false, true] {
        let mut plan = CheckFactPlan::default();
        configure_catalog_supplement_plan(&config, &mut plan, live).unwrap();
        assert!(input.uses_catalog(&rule.rule, live, migrations));
        assert!(plan.postgres_grouping);
    }
}

#[test]
fn trigger_function_naming_alone_warns_without_function_inventory() {
    let root = root();
    let sql = fixture("01_accounts.sql");
    let sources = source_store_for_files(std::slice::from_ref(&sql));
    let config = load_v2_config(&root, Some(&fixture("trigger-function-naming.yml"))).unwrap();
    let mut plan = CheckFactPlan::default();
    configure_catalog_supplement_plan(&config, &mut plan, false).unwrap();
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        vec![sql],
        Vec::new(),
        plan,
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
    let matching: Vec<_> = result
        .warnings
        .iter()
        .filter(|warning| {
            warning.contains(
                "postgres-object-naming cannot inspect function names from migration replay",
            )
        })
        .collect();
    assert_eq!(matching.len(), 1, "{:?}", result.warnings);
}
