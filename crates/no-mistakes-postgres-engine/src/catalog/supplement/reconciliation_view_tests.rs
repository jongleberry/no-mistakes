use super::{supplement_from_value, CatalogTreatment};
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn changed_enum_literal_casts_in_a_view_still_conflict() {
    let sql = "CREATE TYPE row_state_a AS ENUM ('queued');
        CREATE TYPE row_state_b AS ENUM ('queued');
        CREATE TABLE rows_tbl (id bigint, state row_state_a);
        CREATE VIEW open_rows AS SELECT id FROM rows_tbl WHERE state <> 'queued'::row_state_a;";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let result = super::supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "views": {
                "open_rows": {
                    "materialized": false,
                    "definition": " SELECT id FROM rows_tbl WHERE state <> 'queued'::row_state_b"
                }
            }
        }),
    )
    .unwrap();
    assert!(result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.open_rows" && conflict.field == "definition"
    }));
}

#[test]
fn cte_shadowing_keeps_physical_relation_drift_visible() {
    let sql = "CREATE TABLE items (id bigint);
        CREATE VIEW item_count AS WITH items AS (SELECT 1 AS id) SELECT id FROM public.items;";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let result = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "views": {
                "item_count": {
                    "materialized": false,
                    "definition": " WITH items AS (SELECT 1 AS id) SELECT id FROM items"
                }
            }
        }),
    )
    .unwrap();
    assert!(result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.item_count" && conflict.field == "definition"
    }));
    let database = result.project(CatalogTreatment::Database).unwrap();
    assert_eq!(
        database.view_relation("item_count").unwrap().definition,
        " WITH items AS (SELECT 1 AS id) SELECT id FROM items"
    );
}

#[test]
fn enum_literal_cast_that_changes_expression_type_still_conflicts() {
    let sql = "CREATE TYPE row_state AS ENUM ('queued');
        CREATE VIEW type_probe AS SELECT pg_catalog.pg_typeof('queued'::row_state) AS literal_type;";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let result = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "views": {
                "type_probe": {
                    "materialized": false,
                    "definition": " SELECT pg_typeof('queued') AS literal_type"
                }
            },
            "enums": { "row_state": { "values": ["queued"] } }
        }),
    )
    .unwrap();
    assert!(result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.type_probe" && conflict.field == "definition"
    }));
}

#[test]
fn comparison_evidence_matches_generated_enum_literal_casts() {
    let sql = "CREATE TYPE row_state AS ENUM ('queued');
        CREATE TABLE rows_tbl (id bigint, state row_state);
        CREATE VIEW open_rows AS SELECT id FROM rows_tbl AS state_rows WHERE state_rows.state <> 'queued';";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let result = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "rows_tbl": {
                    "columns": {
                        "id": { "dataType": "bigint", "nullable": true, "ordinalPosition": 1 },
                        "state": { "dataType": "row_state", "nullable": true, "ordinalPosition": 2 }
                    },
                    "indexes": {}
                }
            },
            "views": {
                "open_rows": {
                    "materialized": false,
                    "definition": " SELECT id FROM rows_tbl AS state_rows WHERE state_rows.state <> 'queued'::row_state"
                }
            },
            "enums": { "row_state": { "values": ["queued"] } }
        }),
    )
    .unwrap();
    assert!(
        !result.conflicts.iter().any(|conflict| {
            conflict.object == "view:public.open_rows" && conflict.field == "definition"
        }),
        "{:?}",
        result.conflicts
    );
}

#[test]
fn uncatalogued_cascaded_view_stays_excluded_from_the_observed_fallback() {
    let sql = include_str!(
        "../../../../../fixtures/postgres/schema-supplement/uncatalogued-cascaded-view.sql"
    );
    let snapshot = include_str!(
        "../../../../../fixtures/postgres/schema-supplement/uncatalogued-cascaded-view.json"
    );
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let result = supplement_from_value(
        &state,
        Some("public"),
        serde_json::from_str(snapshot).unwrap(),
    )
    .unwrap();
    let skip = result.project(CatalogTreatment::Skip).unwrap();
    assert!(skip.views().next().is_none());
    assert!(skip.table("accounts").is_some());
    assert!(result
        .has_complete_skip_category(no_mistakes_postgres_sql::SchemaCoverageCategory::Columns));
    assert!(!result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.legacy_ids" && conflict.field == "presence"
    }));
    let observed = result
        .project_observed()
        .expect("uncatalogued view should build a fallback")
        .unwrap();
    assert_eq!(
        observed.coverage(),
        crate::CatalogCoverage::Complete,
        "fallback coverage must ignore gaps targeted at the excluded view"
    );
    assert!(observed.views().next().is_none());
    assert!(observed.table("accounts").is_some());
}

mod column_qualifiers;
mod conservative_qualifiers;
