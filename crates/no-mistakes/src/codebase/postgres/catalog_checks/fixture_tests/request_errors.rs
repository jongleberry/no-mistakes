use super::*;

#[test]
fn ordering_catalog_binds_only_ordering_rules_and_read_errors_do_not_cache() {
    let root = root();
    let sources = source_store_for_files(&[fixture("ordering-catalog.json")]);
    let config = load_v2_config(&root, Some(&fixture("saved.yml"))).unwrap();
    let input = ProjectInput {
        root: &root,
        sources: &sources,
        schema: Some("public"),
        live: None,
        treatment: CatalogConflictTreatment::Sql,
        severity: CatalogConflicts::Warn,
        collect_gaps: false,
    };
    let mut cache = Projections::default();
    let mut reports = Reports::default();
    let facts = CheckFactMap::default();
    let missing = Scope {
        escaped_roots: vec![],
        shape: false,
        migrations: vec![],
        path: "missing-catalog.json".into(),
    };
    assert!(cache
        .prepare(missing.clone(), input, &facts, &mut reports)
        .unwrap_err()
        .to_string()
        .contains("missing-catalog.json"));
    assert!(cache.primary.is_empty());
    let ordering = Scope {
        escaped_roots: vec![],
        shape: false,
        migrations: vec![],
        path: "ordering-catalog.json".into(),
    };
    let key = cache
        .prepare(ordering, input, &facts, &mut reports)
        .unwrap()
        .unwrap();
    assert_eq!(cache.primary[&key].coverage(), CatalogCoverage::Ordering);
    let column_rule = &config.rules[0];
    let ordering_rule = RuleDef {
        rule: "postgres-conflict-ordering".into(),
        ..column_rule.clone()
    };
    assert!(!cache.can_bind(&key, column_rule));
    assert!(cache.can_bind(&key, &ordering_rule));
    assert!(cache.prepare(missing, input, &facts, &mut reports).is_err());
}

#[test]
fn scope_planning_and_projection_reject_invalid_request_inputs() {
    let root = root();
    let sources = source_store_for_files(&[]);
    let config_for = |name: &str| {
        serde_yaml::from_str::<NoMistakesConfig>(&std::fs::read_to_string(fixture(name)).unwrap())
            .unwrap()
    };
    let invalid_path = config_for("invalid-catalog-path.yml");
    assert!(
        configure_catalog_supplement_plan(&invalid_path, &mut CheckFactPlan::default(), false)
            .is_err()
    );

    let mut config = config_for("invalid-catalog-option.yml");
    assert!(
        configure_catalog_supplement_plan(&config, &mut CheckFactPlan::default(), false).is_err()
    );
    let facts = CheckFactMap::default();
    let prepare = |config: &NoMistakesConfig| {
        catalog_checks(CatalogCheckInputs {
            root: &root,
            config,
            facts: &facts,
            files: &[],
            sources: &sources,
            request: CatalogCheckRequest {
                connection_env: None,
                conflicts: None,
                treatment: None,
            },
        })
    };
    assert!(prepare(&config).is_err());
    let invalid: Vec<Vec<CatalogConflictAllowance>> =
        serde_json::from_str(&std::fs::read_to_string(fixture("invalid-allowances.json")).unwrap())
            .unwrap();
    config.postgres_catalog.allow = invalid.into_iter().next().unwrap();
    assert!(prepare(&config)
        .err()
        .unwrap()
        .to_string()
        .contains("non-empty reason"));
    let mut config = load_v2_config(&root, Some(&fixture("saved.yml"))).unwrap();
    config.rules[0].options["schemaCatalogPath"] = serde_yaml::Value::String(String::new());
    config.postgres_catalog.sql_include = vec!["[".into()];
    assert!(prepare(&config).is_err());
}
