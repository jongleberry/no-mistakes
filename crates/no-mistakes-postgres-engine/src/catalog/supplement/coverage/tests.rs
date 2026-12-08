use crate::catalog::from_state::snapshot_from_state;
use crate::catalog::supplement::{
    load_saved_projection, supplement_from_file, CatalogTreatment, SavedCatalogProjection,
};
use crate::test_support::FsSources;
use crate::SchemaState;
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaCoverageCategory as Category};
use std::path::PathBuf;

fn coverage_scoping_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/coverage-scoping")
}

#[test]
fn omitted_partition_leaf_opaque_statement_removes_database_column_coverage() {
    let sql = "
        CREATE TABLE parent_events (id bigint, created_at timestamptz) PARTITION BY RANGE (created_at);
        CREATE TABLE events_2025 PARTITION OF parent_events FOR VALUES FROM ('2025-01-01') TO ('2026-01-01');
        ALTER TABLE events_2025 SET (autovacuum_enabled = true);
    ";
    let mut facts = extract_migration_facts(sql);
    for event in &mut facts.schema_events {
        if let no_mistakes_postgres_sql::SqlSchemaEventKind::OpaqueAlter { categories, .. } =
            &mut event.kind
        {
            *categories = vec![Category::Columns];
        }
    }
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let sql_snap = snapshot_from_state(&state, Some("public"));
    let mut observed = snapshot_from_state(
        &SchemaState::from_named_files(&[(
            "00.sql",
            &extract_migration_facts(
                "CREATE TABLE parent_events (id bigint, created_at timestamptz) PARTITION BY RANGE (created_at);",
            ),
        )]),
        Some("public"),
    );
    observed
        .tables
        .get_mut("parent_events")
        .unwrap()
        .omitted_partition_leaves = Some(1);
    let database_categories = super::database(
        &state,
        &sql_snap,
        &super::ObservedCoverage::from_snapshot(&observed),
        Some("public"),
    );
    assert!(
        !database_categories.contains(&Category::Columns),
        "{database_categories:?}"
    );
}

#[test]
fn saved_entrypoints_preserve_none_schema_and_detect_function_only_migrations() {
    let root = coverage_scoping_root();
    let multi_sql = "
        CREATE TABLE public.orders (id bigint PRIMARY KEY);
        CREATE SCHEMA app;
        CREATE TABLE app.items (id integer PRIMARY KEY);
    ";
    let state = SchemaState::from_named_files(&[("01.sql", &extract_migration_facts(multi_sql))]);
    let supplement = supplement_from_file(&state, None, &root, "catalog.json", &FsSources).unwrap();
    let catalog = supplement.project(CatalogTreatment::Sql).unwrap();
    assert!(catalog.table("public.orders").is_some());
    assert!(catalog.table("app.items").is_some());
    assert_eq!(catalog.table_line("public.orders"), 6);
    assert_eq!(catalog.column_line("public.orders", "id"), 9);

    let loaded = load_saved_projection(&state, None, &root, "catalog.json", &FsSources).unwrap();
    let SavedCatalogProjection::Supplement(loaded_supp) = loaded else {
        panic!("expected supplement projection");
    };
    let loaded_catalog = loaded_supp.project(CatalogTreatment::Sql).unwrap();
    assert!(loaded_catalog.table("app.items").is_some());

    let fn_only = SchemaState::from_named_files(&[(
        "01.sql",
        &extract_migration_facts(
            "CREATE FUNCTION public.ping() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;",
        ),
    )]);
    let fn_loaded =
        load_saved_projection(&fn_only, None, &root, "catalog.json", &FsSources).unwrap();
    assert!(matches!(fn_loaded, SavedCatalogProjection::Supplement(_)));
}

#[test]
fn lagging_ctas_removed_from_database_projection_preserves_complete_database_columns() {
    let sql = "
        CREATE TABLE public.accounts (id integer PRIMARY KEY);
        CREATE TABLE public.opaque_notes AS SELECT id FROM public.accounts;
    ";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let observed = serde_json::json!({
        "formatVersion": 2,
        "coverage": "complete",
        "schema": "public",
        "tables": {
            "accounts": {
                "relationKind": "table",
                "columns": { "id": { "dataType": "integer", "nullable": false, "ordinalPosition": 1 } },
                "primaryKey": { "columns": ["id"] },
                "indexes": {
                    "accounts_pkey": {
                        "unique": true, "primary": true, "constraintBacked": true,
                        "valid": true, "ready": true, "accessMethod": "btree",
                        "keys": [{ "column": "id", "expression": "id" }]
                    }
                },
                "rowSecurity": { "enabled": false, "forced": false, "policies": {} }
            }
        }
    });
    let supplement =
        crate::catalog::supplement::supplement_from_value(&state, None, observed).unwrap();
    assert!(!supplement.has_complete_category(Category::Columns));
    assert!(supplement.has_complete_database_category(Category::Columns));
    let db = supplement.project(CatalogTreatment::Database).unwrap();
    assert_eq!(db.coverage(), crate::catalog::CatalogCoverage::Complete);
}

#[test]
fn mixed_schema_preserves_scalar_and_array_local_enum_column_types_without_conflict() {
    let sql = "
        CREATE TYPE public.status AS ENUM ('draft', 'open');
        CREATE SCHEMA shared;
        CREATE TYPE shared.ext_state AS ENUM ('pending', 'done');
        CREATE TABLE public.orders (
            id bigint PRIMARY KEY,
            state public.status NOT NULL,
            tags public.status[] NOT NULL,
            ext shared.ext_state NOT NULL
        );
        CREATE SCHEMA app;
        CREATE TABLE app.items (id integer PRIMARY KEY);
    ";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let observed = serde_json::json!({
        "formatVersion": 2,
        "coverage": "complete",
        "schema": "public",
        "enums": {
            "status": { "values": ["draft", "open"] },
            "shared.ext_state": { "values": ["pending", "done"] }
        },
        "tables": {
            "orders": {
                "relationKind": "table",
                "columns": {
                    "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 },
                    "state": { "dataType": "status", "nullable": false, "ordinalPosition": 2 },
                    "tags": { "dataType": "status[]", "nullable": false, "ordinalPosition": 3 },
                    "ext": { "dataType": "shared.ext_state", "nullable": false, "ordinalPosition": 4 }
                },
                "primaryKey": { "columns": ["id"] },
                "indexes": {
                    "orders_pkey": {
                        "unique": true, "primary": true, "constraintBacked": true,
                        "valid": true, "ready": true, "accessMethod": "btree",
                        "keys": [{ "column": "id", "expression": "id" }]
                    }
                },
                "rowSecurity": { "enabled": false, "forced": false, "policies": {} }
            }
        }
    });
    let supplement =
        crate::catalog::supplement::supplement_from_value(&state, None, observed).unwrap();
    assert!(
        !supplement
            .conflicts
            .iter()
            .any(|conflict| conflict.field == "dataType"),
        "{:?}",
        supplement.conflicts
    );
    let sql_catalog = supplement.project(CatalogTreatment::Sql).unwrap();
    assert!(sql_catalog.enum_type("public.status").is_some());
    assert!(sql_catalog.enum_type("shared.ext_state").is_some());
}

#[test]
fn scoped_database_coverage_ignores_excluded_schema_table_with_same_bare_name() {
    let sql = "
        CREATE SCHEMA audit;
        CREATE TABLE audit.accounts (id integer PRIMARY KEY);
    ";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let observed = serde_json::json!({
        "formatVersion": 2,
        "coverage": "complete",
        "schema": "public",
        "tables": {
            "accounts": {
                "relationKind": "table",
                "columns": { "id": { "dataType": "integer", "nullable": false, "ordinalPosition": 1 } },
                "primaryKey": { "columns": ["id"] },
                "indexes": {
                    "accounts_pkey": {
                        "unique": true, "primary": true, "constraintBacked": true,
                        "valid": true, "ready": true, "accessMethod": "btree",
                        "keys": [{ "column": "id", "expression": "id" }]
                    }
                },
                "rowSecurity": { "enabled": false, "forced": false, "policies": {} }
            }
        }
    });
    let supplement =
        crate::catalog::supplement::supplement_from_value(&state, Some("public"), observed)
            .unwrap();
    assert!(supplement.has_complete_database_category(Category::Rls));
    let db = supplement.project(CatalogTreatment::Database).unwrap();
    assert_eq!(db.coverage(), crate::catalog::CatalogCoverage::Complete);
}
