use super::*;
use no_mistakes_core::codebase::rules::validate_options::validate_rule_options;
use no_mistakes_core::config::v2::NoMistakesConfig;

#[test]
fn standalone_check_with_files_collects_sql_only_findings() {
    crate::tests::install_for_test();
    let base = no_mistakes_core::test_support::rule_fixture_root(RULE_ID);
    let root = base.join("scalar-subqueries");
    let config_path = base.parent().unwrap().join("configs/enabled-sql.yml");
    let config: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(&config_path).unwrap()).unwrap();
    let files = vec![root.join("queries/check.sql")];
    let findings = check_with_files(&root, &config, &files).unwrap();
    assert_eq!(findings.len(), 2);
}

#[test]
fn validates_invalid_options_early() {
    crate::tests::install_for_test();
    let configs = no_mistakes_core::test_support::rule_fixture_root(RULE_ID)
        .parent()
        .unwrap()
        .join("configs");
    for (file, expected) in [
        ("invalid-unknown-option.yml", "unknownFlag"),
        ("invalid-missing-executor.yml", "importSpecifier"),
        ("invalid-both-executors.yml", "extraExecutorNames"),
        ("invalid-glob.yml", "sqlInclude"),
        ("invalid-unanalyzable.yml", "unanalyzableSql"),
    ] {
        let path = configs.join(file);
        let config: NoMistakesConfig =
            serde_yaml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let err = validate_rule_options(&configs, &path, &config, &|_| None)
            .expect_err(file)
            .to_string();
        assert!(
            err.contains(expected),
            "{file}: expected error containing `{expected}`, got `{err}`"
        );
    }
}

#[test]
fn covers_option_filters_error_paths_missing_sql_and_unprepared_dispatch() {
    crate::tests::install_for_test();
    let base = no_mistakes_core::test_support::rule_fixture_root(RULE_ID);
    let root =
        no_mistakes_core::codebase::ts_resolver::normalize_path(&base.join("scalar-subqueries"));
    let config_path = base.parent().unwrap().join("configs/enabled-sql.yml");
    let config: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(&config_path).unwrap()).unwrap();
    let existing = root.join("queries/check.sql");
    let missing = root.join("queries/missing.sql");
    let existing_files = vec![existing.clone()];
    let files = vec![existing, missing];

    let snapshot = no_mistakes_core::codebase::ts_source::VisiblePathSnapshot::from_tracked_paths(
        &root,
        &existing_files,
    );
    let sources = snapshot.source_store_for(&root);
    let findings =
        no_mistakes_core::codebase::rules::filesystem_dispatch::run_filesystem_rules_with_config_snapshot_catalog_sources_and_facts(
            &root,
            &config,
            &existing_files,
            no_mistakes_core::codebase::rules::filesystem_dispatch::PreparedFilesystemRuleInputs { dependency_graph: None,
                session: None,
                snapshot: &snapshot,
                next_config_resolver: None,
                vitest_catalog: None,
                sources: sources.clone(),
                workflow_documents: None,
                tsconfig_gate_project_inputs: None,
                config_path: None,
            },
            None,
        )
        .unwrap();
    assert_eq!(findings.len(), 2);

    assert!(
        no_mistakes_core::codebase::rules::filesystem_dispatch::run_filesystem_rules_with_config_snapshot_catalog_sources_and_facts(
            &root,
            &config,
            &files,
            no_mistakes_core::codebase::rules::filesystem_dispatch::PreparedFilesystemRuleInputs { dependency_graph: None,
                session: None,
                snapshot: &snapshot,
                next_config_resolver: None,
                vitest_catalog: None,
                sources: sources.clone(),
                workflow_documents: None,
                tsconfig_gate_project_inputs: None,
                config_path: None,
            },
            None,
        )
        .is_err()
    );

    let bad_config: NoMistakesConfig = serde_yaml::from_str(
        "rules:\n  - rule: postgres-no-duplicate-keyed-lookups\n    scope: repository\n    options:\n      unknownFlag: true\n",
    )
    .unwrap();
    let empty_facts = no_mistakes_core::codebase::check_facts::CheckFactMap::default();
    assert!(
        check_with_files_sources_and_facts(&root, &bad_config, &files, &sources, &empty_facts)
            .is_err()
    );

    let bad_glob_config: NoMistakesConfig = serde_yaml::from_str(
        "rules:\n  - rule: postgres-no-duplicate-keyed-lookups\n    scope: repository\n    options:\n      include: ['[']\n",
    )
    .unwrap();
    assert!(check_with_files_sources_and_facts(
        &root,
        &bad_glob_config,
        &files,
        &sources,
        &empty_facts
    )
    .is_err());
}
