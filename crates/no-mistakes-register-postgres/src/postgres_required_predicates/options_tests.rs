// Output cases moved to cli_postgres_snapshot_required_predicates.
use super::*;
use no_mistakes_core::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use no_mistakes_postgres_rules::required_predicates::RelationOption;
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-required-predicates/fixture")
            .join(name),
    )
}

fn config_yaml(yaml: &str) -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: crate::tests::fixture_rule_options(yaml),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn invalid_exclude_glob_errors() {
    let root = fixture("fail");
    let sql = root.join("sql/001.sql");
    let error = check_with_files(&root, &config_yaml("exclude: ['[']"), &[sql]).expect_err("glob");
    assert!(error.to_string().contains("invalid glob"), "{error}");
}

#[test]
fn dynamic_unparseable_and_unrelated_tables() {
    let relations = "sqlInclude: [\"sql/**/*.sql\"]\nrelations:\n  - table: topics\n    require: [\"parent_id IS NOT NULL\"]";
    let unrelated = compile_options(&Options {
        relations: vec![RelationOption {
            table: "accounts".into(),
            require: vec!["id IS NOT NULL".into()],
            ..Default::default()
        }],
        ..Default::default()
    })
    .unwrap();
    let root = fixture("fail");
    let sql = root.join("sql/001.sql");
    let sources = super::super::source_store_for_files(std::slice::from_ref(&sql));
    let facts = no_mistakes_core::codebase::postgres::prepare_rule_sql_facts(
        &root,
        std::slice::from_ref(&sql),
        std::sync::Arc::clone(&sources),
        &config_yaml(relations),
        &[RULE_ID],
    )
    .unwrap();
    let findings = scan::scan(
        &root,
        &unrelated,
        std::slice::from_ref(&sql),
        &sources,
        Some(&facts),
    )
    .unwrap();
    let findings = findings.finish();
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn unprojected_procedural_sql_keeps_required_predicate_uncertainty() {
    let root = fixture("procedural-uncertainty");
    let sql = root.join("sql/001.sql");
    let config = config_yaml(
        "sqlInclude: ['sql/**/*.sql']\nunanalyzableSql: fail\nrelations:\n  - table: topics\n    require: ['parent_id IS NOT NULL']",
    );
    let findings = check_with_files(&root, &config, &[sql]).unwrap();
    assert_eq!(findings.len(), 3, "{findings:#?}");
}
