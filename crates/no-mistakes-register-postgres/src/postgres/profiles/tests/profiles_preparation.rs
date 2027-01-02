#[test]
fn invalid_schema_and_statement_options_stop_request_planning() {
    for rule in ["postgres-identifier-length", "postgres-sql-shape-policy"] {
        let config = NoMistakesConfig {
            rules: vec![RuleDef {
                rule: rule.into(),
                scope: Some(RuleScope::Repository),
                options: serde_yaml::from_str("sqlInclude: false\nexecutorNames: []").unwrap(),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(configure_prepared_postgres_plan(
            std::path::Path::new("/repo"),
            &config,
            &mut Default::default()
        )
        .unwrap_err()
        .to_string()
        .contains("sqlInclude"));
    }
}

#[test]
fn bounded_rule_alone_requests_bounds_and_standalone_preparation_keeps_them() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-bounded-statements/fixture/prepared-demand");
    let file = root.join("queries.sql");
    let files = vec![file.clone()];
    let snapshot = no_mistakes_core::codebase::ts_source::VisiblePathSnapshot::from_paths(&root, &files);
    let sources = snapshot.source_store_for(&root);
    for (rule, expected) in [
        ("postgres-required-predicates", false),
        ("postgres-sql-shape-policy", false),
        ("postgres-bounded-statements", true),
    ] {
        let config = rule_config(rule);
        let mut plan = no_mistakes_core::codebase::check_facts::CheckFactPlan::default();
        configure_prepared_postgres_plan(std::path::Path::new("/repo"), &config, &mut plan)
            .unwrap();
        assert!(plan.postgres_dml);
        assert_eq!(plan.postgres_bounds, expected, "{rule}");
        let prepared = prepare_rule_sql_facts(
            &root,
            &files,
            std::sync::Arc::clone(&sources),
            &config,
            &[rule],
        )
        .unwrap();
        let statements = prepared.postgres().statements(&file, None).unwrap();
        assert_eq!(
            statements[0].bounds.len(),
            if expected { 3 } else { 0 },
            "{rule}"
        );
    }
    assert_eq!(sources.physical_read_count(), 1);
}

#[test]
fn every_embedded_rule_requires_explicit_executor_selection() {
    use crate::postgres::extract_embedded_sql_from_source;
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/embedded/string-literal.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let mut ids = PREPARED_EMBEDDED_SQL_RULE_IDS.to_vec();
    ids.retain(|id| *id != "postgres-catalog-counts");
    ids.extend([
        "postgres-idempotent-insert",
        "postgres-require-query-annotation",
    ]);
    for rule_id in ids {
        for (yaml, expected_calls) in [
            ("executorNames: []", 0),
            ("importSpecifier: '@example/db'", 1),
            ("executorNames: [query]", 1),
            ("importSpecifier: '@other/db'", 0),
        ] {
            let mut config = NoMistakesConfig::default();
            config.rules.push(RuleDef {
                rule: rule_id.to_string(),
                scope: Some(RuleScope::Repository),
                options: serde_yaml::from_str(yaml).unwrap(),
                ..RuleDef::default()
            });
            let profiles = configured_embedded_sql_options(&config, &[rule_id]).unwrap();
            // SQL-file-only statement policy has no executor projection at all.
            let calls: usize = profiles
                .iter()
                .map(|profile| {
                    extract_embedded_sql_from_source(&path, &source, profile)
                        .calls
                        .len()
                })
                .sum();
            assert_eq!(calls, expected_calls, "{rule_id}: {yaml}");
        }
    }
}

#[test]
fn catalog_counts_embedded_projection_does_not_request_dml_facts() {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: "postgres-catalog-counts".to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str(
            "importSpecifier: '@example/db'\nshapes: [{name: materialized, select: {kind: sql-shape, shape: materialized}}]",
        )
        .unwrap(),
        ..RuleDef::default()
    });
    let ids = ["postgres-catalog-counts"];
    assert!(!prepare_requests::dml_facts_requested(
        &config, &ids, &ids, false, false, true,
    ));
}

#[test]
fn catalog_counts_executor_projection_requires_a_sql_shape() {
    for (shape, expected) in [
        ("{name: tables, select: {kind: tables}}", false),
        ("{name: materialized, select: {kind: sql-shape, shape: materialized}}", true),
    ] {
        let mut config = NoMistakesConfig::default();
        config.rules.push(RuleDef {
            rule: "postgres-catalog-counts".to_string(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str(&format!(
                "importSpecifier: '@example/db'\nshapes: [{shape}]"
            ))
            .unwrap(),
            ..RuleDef::default()
        });
        assert_eq!(
            !configured_embedded_sql_options(&config, &["postgres-catalog-counts"])
                .unwrap()
                .is_empty(),
            expected,
            "{shape}"
        );
    }
}

#[test]
fn standalone_no_offset_rejects_an_invalid_low_effort_include() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-no-offset/fixture/assembled-origin");
    let config: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(root.join("invalid-low-include.yml")).unwrap())
            .unwrap();
    let files = vec![root.join("query.ts")];
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let Err(error) = prepare_rule_sql_facts(&root, &files, sources, &config, &["postgres-no-offset"])
    else {
        panic!("an invalid low-effort include must stop standalone preparation");
    };
    let message = error.to_string();
    assert!(message.contains("postgres-no-offset"), "{message}");
    assert!(message.contains("include contains invalid glob"), "{message}");
}
