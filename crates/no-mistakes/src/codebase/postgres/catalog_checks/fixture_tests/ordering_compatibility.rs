use super::*;

#[test]
fn saved_ordering_catalog_still_binds_ordering_rules_with_replayable_migrations() {
    let root = root();
    let paths = [
        fixture("01_accounts.sql"),
        fixture("partial-evidence.ts"),
        fixture("ordering-with-migrations.json"),
    ];
    let sources = source_store_for_files(&paths);
    let config = load_v2_config(&root, Some(&fixture("ordering-with-migrations.yml"))).unwrap();
    let mut plan = CheckFactPlan::default();
    configure_catalog_supplement_plan(&config, &mut plan, false).unwrap();
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        paths.to_vec(),
        Vec::new(),
        plan,
        None,
        Arc::clone(&sources),
    );
    let result = catalog_checks(CatalogCheckInputs {
        root: &root,
        config: &config,
        facts: &facts,
        files: &paths,
        sources: &sources,
        request: CatalogCheckRequest {
            connection_env: None,
            conflicts: None,
            treatment: None,
        },
    })
    .unwrap()
    .unwrap();

    assert!(result.errors.is_empty(), "{:#?}", result.errors);
    assert!(result.alternate.is_none());
    assert!(result.config.rules[0].enabled);
    assert!(result.config.rules[1].enabled);
    assert!(result.config.rules[2].enabled);
    assert!(!result.config.rules[3].enabled);
    let alias = result.config.rules[0].options["schemaCatalogPath"]
        .as_str()
        .unwrap();
    assert_eq!(
        result.config.rules[1].options["schemaCatalogPath"].as_str(),
        Some(alias)
    );
    assert_eq!(
        result.config.rules[2].options["schemaCatalogPath"].as_str(),
        Some(alias)
    );
    let catalog = result.facts.postgres_ordering_catalog(alias).unwrap();
    assert_eq!(catalog.coverage(), CatalogCoverage::Ordering);
    assert!(catalog.table("account_archive").is_none());
    let indexes = &catalog.table("accounts").unwrap().indexes;
    assert_eq!(indexes.len(), 1);
    assert_eq!(indexes[0].name, "accounts_id_idx");
    assert!(indexes[0].valid && indexes[0].ready && indexes[0].live);
    assert!(result.facts.postgres_schema_catalog(alias).is_err());
}

#[test]
fn replay_uses_the_narrowed_project_scope_without_root_fallback() {
    let root = root();
    let config = load_v2_config(&root, Some(&fixture("migration-project-scope.yml"))).unwrap();
    let scopes = config
        .rules
        .iter()
        .map(|rule| {
            let input: RuleInput = rule.try_rule_options().unwrap();
            migration_scope(&config, rule, &input)
        })
        .collect::<Vec<_>>();
    assert_eq!(scopes, [vec!["01_accounts.sql".to_string()], vec![]]);
}

#[test]
fn generated_column_writes_runs_without_catalog_and_binds_ordering_catalog() {
    let root = root();
    let paths = [
        fixture("01_accounts.sql"),
        fixture("partial-evidence.ts"),
        fixture("ordering-with-migrations.json"),
    ];
    let sources = source_store_for_files(&paths);
    let mut config = load_v2_config(&root, Some(&fixture("ordering-with-migrations.yml"))).unwrap();
    let without_catalog = RuleDef {
        rule: "postgres-no-generated-column-writes".into(),
        options: serde_yaml::from_str("executorNames: []\nsqlInclude:\n  - 01_accounts.sql\n")
            .unwrap(),
        ..config.rules[0].clone()
    };
    let with_ordering_catalog = RuleDef {
        rule: "postgres-no-generated-column-writes".into(),
        options: serde_yaml::from_str(
            "executorNames: []\nschemaCatalogPath: ordering-with-migrations.json\n",
        )
        .unwrap(),
        ..config.rules[0].clone()
    };
    config.rules.push(without_catalog);
    config.rules.push(with_ordering_catalog);

    let mut plan = CheckFactPlan::default();
    configure_catalog_supplement_plan(&config, &mut plan, false).unwrap();
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        paths.to_vec(),
        Vec::new(),
        plan,
        None,
        Arc::clone(&sources),
    );
    let result = catalog_checks(CatalogCheckInputs {
        root: &root,
        config: &config,
        facts: &facts,
        files: &paths,
        sources: &sources,
        request: CatalogCheckRequest {
            connection_env: None,
            conflicts: None,
            treatment: None,
        },
    })
    .unwrap()
    .unwrap();

    assert!(result.errors.is_empty(), "{:#?}", result.errors);
    let no_catalog_rule = &result.config.rules[4];
    let ordering_rule = &result.config.rules[5];
    assert!(no_catalog_rule.enabled);
    assert!(no_catalog_rule
        .options
        .get("schemaCatalogPath")
        .and_then(serde_yaml::Value::as_str)
        .is_none_or(str::is_empty));
    assert!(
        !result
            .warnings
            .iter()
            .any(|warning| warning.contains("postgres-no-generated-column-writes")),
        "{:#?}",
        result.warnings
    );

    assert!(ordering_rule.enabled);
    let expected_alias = result.config.rules[0].options["schemaCatalogPath"]
        .as_str()
        .unwrap();
    assert_eq!(
        ordering_rule.options["schemaCatalogPath"].as_str(),
        Some(expected_alias)
    );
}
