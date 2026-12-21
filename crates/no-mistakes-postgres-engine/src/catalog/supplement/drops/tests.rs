use crate::catalog::snapshot::Snapshot;
use crate::catalog::supplement::{supplement_from_value, CatalogTreatment};
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn reconcile_skips_out_of_scope_drops_and_reports_in_scope_presence_conflict() {
    let sql = "DROP TABLE other.gone;\nDROP TABLE public.gone;";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let mut source: Snapshot = serde_json::from_value(serde_json::json!({
        "formatVersion": 2,
        "coverage": "complete",
        "schema": "public",
        "tables": { "gone": {} }
    }))
    .unwrap();
    let baseline = Snapshot::default();
    let mut conflicts = Vec::new();
    let stale_entries: Vec<_> =
        super::reconcile(&state, &baseline, &mut source, &mut conflicts).collect();
    assert_eq!(stale_entries.len(), 1);
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].object, "table:public.gone");
    assert_eq!(conflicts[0].field, "presence");
}

#[test]
fn catalog_only_rename_reports_presence_conflict_and_removes_stale_sql_table() {
    let sql = "ALTER TABLE public.legacy RENAME TO current_items;";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let result = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "legacy": {
                    "columns": { "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 } },
                    "primaryKey": { "columns": ["id"] },
                    "indexes": { "legacy_pkey": { "unique": true, "primary": true, "constraintBacked": true, "valid": true, "ready": true, "accessMethod": "btree", "keys": [{ "column": "id", "expression": "id" }] } }
                }
            }
        }),
    )
    .unwrap();
    assert!(
        result
            .conflicts
            .iter()
            .any(|c| c.field == "presence" && c.object == "table:public.legacy"),
        "{:?}",
        result.conflicts
    );
    assert!(result
        .project(CatalogTreatment::Sql)
        .unwrap()
        .table("legacy")
        .is_none());
    assert!(result
        .project(CatalogTreatment::Database)
        .unwrap()
        .table("legacy")
        .is_some());
}

#[test]
fn opaque_schema_rename_after_drop_retains_catalog_table_without_presence_conflict() {
    let sql = "
        DROP TABLE public.items;
        ALTER SCHEMA public RENAME TO retired;
        ALTER SCHEMA incoming RENAME TO public;
    ";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let result = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "items": {
                    "columns": { "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 } },
                    "primaryKey": { "columns": ["id"] },
                    "indexes": { "items_pkey": { "unique": true, "primary": true, "constraintBacked": true, "valid": true, "ready": true, "accessMethod": "btree", "keys": [{ "column": "id", "expression": "id" }] } }
                }
            }
        }),
    )
    .unwrap();
    assert!(
        !result
            .conflicts
            .iter()
            .any(|c| c.field == "presence" && c.object == "table:public.items"),
        "{:?}",
        result.conflicts
    );
    assert!(result
        .project(CatalogTreatment::Sql)
        .unwrap()
        .table("items")
        .is_some());
}

#[test]
fn unrelated_schema_rename_after_drop_keeps_presence_conflict_in_sql_treatment() {
    let sql = "
        DROP TABLE public.items;
        ALTER SCHEMA staging RENAME TO archive;
    ";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let result = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "items": {
                    "columns": { "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 } },
                    "primaryKey": { "columns": ["id"] },
                    "indexes": { "items_pkey": { "unique": true, "primary": true, "constraintBacked": true, "valid": true, "ready": true, "accessMethod": "btree", "keys": [{ "column": "id", "expression": "id" }] } }
                }
            }
        }),
    )
    .unwrap();
    assert!(
        result
            .conflicts
            .iter()
            .any(|c| c.field == "presence" && c.object == "table:public.items"),
        "{:?}",
        result.conflicts
    );
    assert!(result
        .project(CatalogTreatment::Sql)
        .unwrap()
        .table("items")
        .is_none());
}

#[test]
fn conditional_unqualified_create_under_fallback_search_path_retains_recreated_sql_table() {
    let sql = "
        SET search_path TO staging, public;
        DROP TABLE public.items;
        DO $$ BEGIN
            IF pg_is_in_recovery() THEN
                CREATE TABLE items (id bigint);
            END IF;
        END $$;
    ";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let result = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "items": {
                    "columns": { "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 } },
                    "primaryKey": { "columns": ["id"] },
                    "indexes": { "items_pkey": { "unique": true, "primary": true, "constraintBacked": true, "valid": true, "ready": true, "accessMethod": "btree", "keys": [{ "column": "id", "expression": "id" }] } }
                }
            }
        }),
    )
    .unwrap();
    assert!(
        !result
            .conflicts
            .iter()
            .any(|c| c.field == "presence" && c.object == "table:public.items"),
        "{:?}",
        result.conflicts
    );
    assert!(result
        .project(CatalogTreatment::Sql)
        .unwrap()
        .table("items")
        .is_some());
}

#[test]
fn drop_schema_cascade_before_unqualified_drop_reports_presence_conflict_and_removes_table() {
    let sql = "
        DROP SCHEMA retired CASCADE;
        SET search_path TO public;
        DROP TABLE orders;
    ";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let result = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "orders": {
                    "columns": { "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 } },
                    "primaryKey": { "columns": ["id"] },
                    "indexes": { "orders_pkey": { "unique": true, "primary": true, "constraintBacked": true, "valid": true, "ready": true, "accessMethod": "btree", "keys": [{ "column": "id", "expression": "id" }] } }
                }
            }
        }),
    )
    .unwrap();
    assert!(
        result
            .conflicts
            .iter()
            .any(|c| c.field == "presence" && c.object == "table:public.orders"),
        "{:?}",
        result.conflicts
    );
    assert!(result
        .project(CatalogTreatment::Sql)
        .unwrap()
        .table("orders")
        .is_none());
}
