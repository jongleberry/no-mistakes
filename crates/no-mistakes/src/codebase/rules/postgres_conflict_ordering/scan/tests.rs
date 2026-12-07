use super::*;
use crate::codebase::postgres::prepare_rule_sql_facts;
use crate::codebase::rules::postgres_conflict_ordering::tests::{config, fixture};
use std::sync::Arc;

#[test]
fn missing_prepared_conflict_locations_return_contextual_errors() {
    let variant_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-conflict-ordering/variants/one-bad");
    let cte_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-sql-verdicts/fixture/consumer-cte-conflict");
    for (root, name, variants, missing_conflict) in [
        (
            fixture("pass-canonical-order"),
            "src/insert.ts",
            false,
            true,
        ),
        (
            fixture("pass-canonical-order"),
            "src/select.ts",
            false,
            false,
        ),
        (variant_root, "src/query.ts", true, true),
        // Missing locations must not hide an INSERT behind its outer SELECT.
        (cte_root, "src/query.ts", false, true),
    ] {
        let root = crate::codebase::ts_resolver::normalize_path(&root);
        let query = root.join(name);
        let files = [query.clone(), root.join("schema.json")];
        let sources = crate::codebase::rules::source_store_for_files(&files);
        let config = config();
        let mut facts =
            prepare_rule_sql_facts(&root, &files, Arc::clone(&sources), &config, &[RULE_ID])
                .unwrap();
        let compiled = super::super::compile_options(&super::super::Options {
            schema_catalog_path: "schema.json".into(),
            import_specifier: "@example/db".into(),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(
            facts
                .embedded_sql(&query, &compiled.embedded)
                .unwrap()
                .calls
                .iter()
                .any(|call| !call.variants.is_empty()),
            variants
        );
        // Simulate an incomplete prepared projection without re-reading or parsing.
        for entry in facts.postgres_mut().embedded.values_mut() {
            for statement in Arc::make_mut(entry.as_mut().unwrap()) {
                statement.variant_locations = None;
            }
        }
        let reads = sources.physical_read_count();
        let result = scan_with_sources(&root, &compiled, &[query], &sources, &facts);
        assert_eq!(sources.physical_read_count(), reads);
        if !missing_conflict {
            assert!(result.unwrap().0.is_empty());
            continue;
        }
        let error = result.expect_err("missing locations must fail closed instead of panicking");
        let message = format!("{error:#}");
        assert!(
            message.contains(if variants {
                "prepared SQL variant facts are missing"
            } else {
                "prepared SQL facts are missing"
            }),
            "{message}"
        );
        assert!(message.contains(name), "{message}");
    }
}

#[test]
fn exact_missing_prepared_conflict_locations_return_an_error() {
    let sql = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/postgres-facts/source/conflict-location-demand.sql"),
    )
    .unwrap();
    let facts = crate::codebase::postgres::extract_sql_statement_facts(&sql);
    assert!(facts.variant_locations.is_none());
    let error = exact::findings(
        "query.ts",
        7,
        &sql,
        &facts,
        &crate::codebase::postgres::SchemaCatalog::default(),
        true,
    )
    .expect_err("missing exact locations must fail closed");
    let message = format!("{error:#}");
    assert!(
        message.contains("prepared SQL conflict locations are missing"),
        "{message}"
    );
    assert!(message.contains("query.ts:7"), "{message}");
}

#[test]
fn abstains_on_skipped_tables_while_keeping_unresolved_arbiter_for_catalogued_tables() {
    let lag_facts = crate::codebase::postgres::extract_migration_facts(
        "CREATE TABLE accounts (id integer PRIMARY KEY); CREATE TABLE invoices (id integer PRIMARY KEY);",
    );
    let lag_state =
        no_mistakes_postgres_sql::SchemaState::from_named_files(&[("01.sql", &lag_facts)]);
    let cat_json = serde_json::json!({
        "formatVersion": 2,
        "coverage": "complete",
        "schema": "public",
        "tables": {
            "accounts": {
                "relationKind": "table",
                "primaryKey": { "name": "accounts_pkey", "columns": ["id"] },
                "columns": {
                    "id": { "dataType": "integer", "nullable": false, "ordinalPosition": 1 }
                },
                "indexes": {
                    "accounts_pkey": {
                        "keys": [{ "expression": "id", "column": "id" }],
                        "unique": true,
                        "primary": true,
                        "constraintBacked": true,
                        "accessMethod": "btree",
                        "valid": true,
                        "ready": true,
                        "live": true
                    }
                }
            }
        }
    });
    let sup = no_mistakes_postgres_engine::catalog::supplement::supplement_from_value(
        &lag_state,
        Some("public"),
        cat_json,
    )
    .unwrap();
    let catalog = sup.project_observed().unwrap().unwrap();
    assert!(catalog.has_skipped_table("invoices"));

    let skipped_sql = "INSERT INTO invoices (id) SELECT input.id FROM unnest($1::integer[]) AS input(id) ORDER BY input.id ON CONFLICT (id) DO NOTHING";
    assert!(super::analysis::findings_for_sql("query.ts", 1, skipped_sql, &catalog, true).is_empty());

    let commented_cols = "INSERT INTO invoices (id) SELECT input.id FROM unnest($1::integer[]) AS input(id) ORDER BY input.id ON /* c */ CONFLICT /* /* nested */ comment */ (id) DO NOTHING";
    assert!(
        super::analysis::findings_for_sql("query.ts", 1, commented_cols, &catalog, true).is_empty()
    );

    let commented_constraint = "INSERT INTO invoices (id) SELECT input.id FROM unnest($1::integer[]) AS input(id) ORDER BY input.id ON CONFLICT -- line comment\n ON /* c */ CONSTRAINT invoices_pkey DO NOTHING";
    assert!(
        super::analysis::findings_for_sql("query.ts", 1, commented_constraint, &catalog, true)
            .is_empty()
    );

    let targetless_sql = "INSERT INTO invoices (id) SELECT input.id FROM unnest($1::integer[]) AS input(id) ORDER BY input.id ON CONFLICT DO NOTHING";
    let targetless = super::analysis::findings_for_sql("query.ts", 1, targetless_sql, &catalog, true);
    assert_eq!(targetless.len(), 1);
    assert_eq!(targetless[0].target.as_deref(), Some("targetless-arbiter"));

    let bad_sql = "INSERT INTO accounts (id) SELECT input.id FROM unnest($1::integer[]) AS input(id) ORDER BY input.id ON CONFLICT (missing_col) DO NOTHING";
    let findings = super::analysis::findings_for_sql("query.ts", 2, bad_sql, &catalog, true);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].target.as_deref(), Some("unresolved-arbiter"));

    let commented_valid = "INSERT INTO accounts (id) SELECT input.id FROM unnest($1::integer[]) AS input(id) ORDER BY input.id ON /* upsert */ CONFLICT (id /* primary key, not external ID ) */) DO NOTHING";
    let commented_findings =
        super::analysis::findings_for_sql("query.ts", 3, commented_valid, &catalog, true);
    assert!(commented_findings.is_empty(), "{commented_findings:?}");

    let line_commented_valid = "INSERT INTO accounts (id) SELECT input.id FROM unnest($1::integer[]) AS input(id) ORDER BY input.id ON CONFLICT (id -- comment, with ) parens\n) DO NOTHING";
    let line_findings =
        super::analysis::findings_for_sql("query.ts", 4, line_commented_valid, &catalog, true);
    assert!(line_findings.is_empty(), "{line_findings:?}");
}
