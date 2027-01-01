use super::*;

#[test]
fn unused_identifier_sources_report_the_authored_config_entry() {
    crate::tests::install_for_test();
    let root = fixture();
    let facts = CheckFactMap::default();
    let sources = super::super::super::source_store_for_files(&[]);
    let graph = no_mistakes_core::codebase::dependencies::graph::test_support::from_raw_maps(
        root.clone(),
        Default::default(),
        Default::default(),
    );
    for (shape, selector) in [
        ("unused", "@example/catalog#getRelationTableNameOrThrow"),
        ("unused-name", "getRelationTableNameOrThrow"),
    ] {
        let config_file = format!(".no-mistakes-{shape}.yml");
        let config =
            no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(&config_file)))
                .unwrap();
        let findings = check(
            &root,
            &config,
            &config.rules[0],
            0,
            &graph,
            &facts,
            Some(&sources),
        )
        .unwrap();
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rule, "unused-allow-entry");
        assert_eq!(findings[0].file, config_file);
        assert_eq!(findings[0].line, 10);
        assert_eq!(findings[0].target.as_deref(), Some(selector));
    }
}

#[test]
fn an_incomplete_source_scope_does_not_claim_a_selector_is_unused() {
    crate::tests::install_for_test();
    let root = fixture();
    let config = no_mistakes_core::config::v2::load_v2_config(
        &root,
        Some(&root.join(".no-mistakes-unused.yml")),
    )
    .unwrap();
    let sources =
        super::super::super::source_store_for_files(&[root.join("apps/worker/unused.ts")]);
    let graph = no_mistakes_core::codebase::dependencies::graph::test_support::from_raw_maps(
        root.clone(),
        Default::default(),
        Default::default(),
    );
    assert!(check(
        &root,
        &config,
        &config.rules[0],
        0,
        &graph,
        &CheckFactMap::default(),
        Some(&sources)
    )
    .unwrap()
    .is_empty());
    for failure in ["parse", "operation", "flow"] {
        let mut ts = no_mistakes_core::codebase::ts_source::facts::TsFileFacts::default();
        match failure {
            "parse" => ts.parse_error = Some("incomplete".into()),
            "operation" => ts.operational_error = Some("incomplete".into()),
            _ => ts.value_flow.incomplete_reason = Some("incomplete".into()),
        }
        let mut facts = CheckFactMap::default();
        facts.ts.insert(
            root.join("apps/worker/unused.ts"),
            {
                let mut __init = no_mistakes_core::codebase::check_facts::CheckFileFacts::default();
                __init.ts = std::sync::Arc::new(ts);
                __init
            }
            .into(),
        );
        assert!(
            check(
                &root,
                &config,
                &config.rules[0],
                0,
                &graph,
                &facts,
                Some(&sources)
            )
            .unwrap()
            .is_empty(),
            "{failure}"
        );
    }
}

#[test]
fn rust_sqlx_files_do_not_make_identifier_source_audit_incomplete() {
    crate::tests::install_for_test();
    let root = fixture();
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.into(),
        scope: Some(no_mistakes_core::config::v2::schema::RuleScope::Repository),
        options: serde_yaml::from_str(
            "importSpecifier: sqlx
executorNames: [query]
include: ['src/**/*.rs']
identifierSources:
  - {module: '@example/catalog', name: fixtureIdentifier}",
        )
        .unwrap(),
        ..RuleDef::default()
    });
    let rust_file = root.join("src/queries.rs");
    let sources = super::super::super::source_store_for_files(&[rust_file]);
    let graph = no_mistakes_core::codebase::dependencies::graph::test_support::from_raw_maps(
        root.clone(),
        Default::default(),
        Default::default(),
    );
    let findings = check(
        &root,
        &config,
        &config.rules[0],
        0,
        &graph,
        &CheckFactMap::default(),
        Some(&sources),
    )
    .unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].rule, "unused-allow-entry");
}

#[test]
fn a_missing_source_inventory_does_not_claim_selectors_are_unused() {
    crate::tests::install_for_test();
    let root = fixture();
    let config = no_mistakes_core::config::v2::load_v2_config(
        &root,
        Some(&root.join(".no-mistakes-unused.yml")),
    )
    .unwrap();
    let graph = no_mistakes_core::codebase::dependencies::graph::test_support::from_raw_maps(
        root.clone(),
        Default::default(),
        Default::default(),
    );
    assert!(check(
        &root,
        &config,
        &config.rules[0],
        0,
        &graph,
        &CheckFactMap::default(),
        None,
    )
    .unwrap()
    .is_empty());
}

fn fixture() -> std::path::PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &no_mistakes_core::test_support::rule_fixture_root("postgres-no-unbounded-sql-identifier")
            .join("issue-3073-workspace-producer"),
    )
}
