// Output cases moved to cli_postgres_snapshot_required_predicates.
use super::*;
use crate::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-required-predicates/fixture")
            .join(name),
    )
}

fn config() -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str(
                "importSpecifier: '@example/db'\nsqlInclude: [\"sql/**/*.sql\"]\nrelations:\n  - table: topics\n    require: [\"parent_id IS NOT NULL\"]",
            )
            .unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn honors_disable_comments() {
    let root = fixture("fail");
    let file = root.join("sql/disabled.sql");
    let mut findings = check_with_files(&root, &config(), std::slice::from_ref(&file)).unwrap();
    assert_eq!(findings.len(), 1, "{findings:#?}");
    let sources = super::super::source_store_for_files(std::slice::from_ref(&file));
    super::super::suppress_rule_findings_with_sources(&root, &mut findings, &sources);
    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn missing_source_file_errors() {
    let root = fixture("fail");
    let missing = root.join("sql/does-not-exist.sql");
    let error = check_with_files(&root, &config(), &[missing]).expect_err("read");
    assert!(
        error.to_string().contains("failed to collect PostgreSQL"),
        "{error}"
    );
}

#[test]
fn invalid_include_glob_errors() {
    let root = fixture("fail");
    let invalid = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str("include: ['[']\nexecutorNames: []").unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let error = check_with_files(&root, &invalid, &[root.join("sql/001.sql")]).expect_err("glob");
    assert!(error.to_string().contains("invalid glob"), "{error}");
}

#[test]
fn rejects_unknown_unanalyzable_sql() {
    let error = compile_options(&Options {
        unanalyzable_sql: "fial".into(),
        ..Default::default()
    })
    .err()
    .expect("mode");
    assert!(error.to_string().contains("unanalyzableSql"), "{error}");
}

#[path = "variant_merged_tests.rs"]
mod variant_merged_tests;

#[test]
fn dropped_partition_skip_avoids_missing_key_finding() {
    use no_mistakes_postgres_engine::catalog::supplement::{supplement_from_value, CatalogTreatment};
    use no_mistakes_postgres_engine::SchemaState;
    use no_mistakes_postgres_sql::extract_migration_facts;

    let sql = "CREATE TABLE events (id bigint) PARTITION BY RANGE (id);";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let supplement = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "coverage": "complete",
            "formatVersion": 2,
            "schema": "public",
            "tables": {
                "events": {
                    "relationKind": "partitioned table",
                    "columns": {"id": {"dataType": "integer", "nullable": true, "ordinalPosition": 1}},
                    "physicalPartition": {"key": "RANGE (id)"}
                }
            }
        }),
    )
    .unwrap();
    let catalog = supplement.project(CatalogTreatment::Skip).unwrap();
    assert!(catalog.skipped().dropped_partition("events"));
    let compiled = compile_options(&Options {
        schema_catalog_path: "schema.json".into(),
        partition_keys: "require".into(),
        ..Default::default()
    })
    .unwrap();
    let findings = scan::catalog::catalog_findings("schema.json", &catalog, &compiled);
    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn inner_scope_and_absent_catalog_resolve_pending_and_unresolved_aliases() {
    use no_mistakes_postgres_engine::{SchemaCatalog, SchemaState};
    use no_mistakes_postgres_sql::{extract_migration_facts, extract_sql_statement_facts};

    let sql = "SELECT * FROM (customers c JOIN orders o ON tenant_id = $1 AND o.account_id = other_col) AS j(x, y, z, w)";
    let stmts = extract_sql_statement_facts(sql);
    let rels = &stmts.selects[0].relations;

    let absent = scan::columns::effective_columns(rels, 1, None);
    assert!(absent.uncertain.contains("account_id"));

    let full_ddl = extract_migration_facts(
        "CREATE TABLE orders (id int, account_id int, tenant_id int);\nCREATE TABLE customers (id int, name text);",
    );
    let full_cat =
        SchemaCatalog::from_schema_state(&SchemaState::from_named_files(&[("01.sql", &full_ddl)]), Some("public"))
            .unwrap();
    let resolved = scan::columns::effective_columns(rels, 1, Some(&full_cat));
    assert!(resolved.present.contains("tenant_id"));
    assert!(resolved.present.contains("account_id"));

    let alias_sql =
        "SELECT * FROM (customers c JOIN orders AS o(a, b) ON o.a = $1 AND o.extra = $2 AND tenant_id = $3) AS j(x, y, z)";
    let alias_stmts = extract_sql_statement_facts(alias_sql);
    let partial_ddl = extract_migration_facts("CREATE TABLE customers (id int, name text);");
    let partial_cat = SchemaCatalog::from_schema_state(
        &SchemaState::from_named_files(&[("01.sql", &partial_ddl)]),
        Some("public"),
    )
    .unwrap();
    let unresolved = scan::columns::effective_columns(
        &alias_stmts.selects[0].relations,
        1,
        Some(&partial_cat),
    );
    assert!(unresolved.unresolved_alias);
    assert!(unresolved.uncertain.contains("extra"));
    assert!(unresolved.uncertain.contains("tenant_id"));
}
