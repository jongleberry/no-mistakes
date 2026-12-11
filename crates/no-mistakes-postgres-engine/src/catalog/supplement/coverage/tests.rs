use super::super::tests::fixture_root;
use super::super::{
    load_saved_projection, static_projection, supplement_from_file, CatalogTreatment,
    SavedCatalogProjection,
};
use crate::catalog::arbiter::{CanonicalOrderKey, ResolvedArbiter};
use crate::catalog::from_state::snapshot_from_state;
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
fn quote_all_identifier_spellings_reconcile_enum_inventory_and_column_types() {
    let root = fixture_root();
    let migration = "quote-all-enums.sql";
    let sql = std::fs::read_to_string(root.join(migration)).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[(migration, &facts)]);

    for catalog in [
        "quote-all-enums-catalog-quoted.json",
        "quote-all-enums-catalog.json",
    ] {
        let result = supplement_from_file(&state, None, &root, catalog, &FsSources).unwrap();
        assert!(
            result.conflicts.is_empty(),
            "{catalog}: {:?}",
            result.conflicts
        );
        let projected = result.project(CatalogTreatment::Sql).unwrap();
        let table = projected.table("public.\"QuoteAllProbe\"").unwrap();
        let types = table
            .columns
            .iter()
            .map(|column| column.data_type.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            types,
            [
                "bigint",
                "public.row_state",
                "public.row_state[]",
                "public.\"bigint\""
            ],
            "{catalog}"
        );
        assert!(projected.enum_type("public.row_state").is_some());
        assert!(projected.enum_type("public.bigint").is_some());
    }
}

#[test]
fn shadowed_enum_keys_do_not_classify_builtin_types_as_enum() {
    let root = fixture_root();
    let migration = "shadowed-enum-mixed.sql";
    let sql = std::fs::read_to_string(root.join(migration)).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[(migration, &facts)]);

    for scope in [None, Some("public")] {
        let unchanged = supplement_from_file(
            &state,
            scope,
            &root,
            "shadowed-enum-mixed-catalog.json",
            &FsSources,
        )
        .unwrap();
        assert!(
            unchanged.conflicts.is_empty(),
            "{scope:?}: {:?}",
            unchanged.conflicts
        );

        let drifted = supplement_from_file(
            &state,
            scope,
            &root,
            "shadowed-enum-mixed-drift.json",
            &FsSources,
        )
        .unwrap();
        assert!(
            drifted.conflicts.iter().any(|conflict| {
                conflict.object == "column:public.rooms.status" && conflict.field == "dataType"
            }),
            "{scope:?}: {:?}",
            drifted.conflicts
        );
        assert!(
            !drifted.conflicts.iter().any(|conflict| {
                conflict.object == "column:public.rooms.title" && conflict.field == "dataType"
            }),
            "{scope:?}: {:?}",
            drifted.conflicts
        );
    }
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

fn load_static_pk_state() -> (PathBuf, SchemaState) {
    let root = fixture_root();
    let name = "static-pk.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    (root, SchemaState::from_named_files(&[(name, &facts)]))
}

#[test]
fn static_projection_proves_immediate_primary_key_without_observed_index_state() {
    let (_, state) = load_static_pk_state();
    let snapshot = super::static_snapshot(&state, Some("public"));
    let snapshot_pk = &snapshot.tables["accounts"].indexes["accounts_pkey"];
    assert!(snapshot_pk.static_uniqueness);
    assert!(!snapshot_pk.valid && !snapshot_pk.ready && snapshot_pk.live == Some(false));
    assert!(!snapshot.tables["accounts"].indexes["accounts_email_idx"].static_uniqueness);

    let catalog = static_projection(&state, Some("public")).unwrap();
    assert_eq!(catalog.unique_keys("accounts"), [vec!["id".to_string()]]);
    assert!(catalog.columns_pin_one_row("accounts", &["id".into()]));
    assert!(!catalog.columns_pin_one_row("accounts", &["email".into()]));
    assert!(catalog.unique_keys("deferred_accounts").is_empty());

    let idx = catalog
        .table("accounts")
        .unwrap()
        .indexes
        .iter()
        .find(|index| index.name == "accounts_pkey")
        .unwrap();
    assert!(!idx.valid && !idx.ready && !idx.live);

    assert_eq!(
        catalog.resolve_columns("accounts", &["id".into()], None),
        ResolvedArbiter::Unresolved
    );
    assert!(!catalog.has_canonical_prefix(
        "accounts",
        &[CanonicalOrderKey {
            expression: "id".into(),
            ascending: true,
            nulls_first: false,
        }]
    ));
}

#[test]
fn observed_invalid_primary_key_clears_static_uniqueness() {
    let (root, state) = load_static_pk_state();
    let result =
        supplement_from_file(&state, None, &root, "static-pk-invalid-db.json", &FsSources).unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    assert!(!sql.columns_pin_one_row("accounts", &["id".into()]));
}

#[test]
fn static_primary_key_deduplicates_observed_unique_key() {
    let root = fixture_root();
    let name = "static-pk-dedup.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let result =
        supplement_from_file(&state, None, &root, "static-pk-dedup-db.json", &FsSources).unwrap();
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    assert_eq!(sql.unique_keys("accounts"), [vec!["id".to_string()]]);
}

#[test]
fn finalized_catalog_projections_override_partial_migration_relation_coverage() {
    use crate::catalog::CatalogCoverage;
    let root = coverage_scoping_root().join("supplement-relation");
    let sql = std::fs::read_to_string(root.join("replay.sql")).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[("replay.sql", &facts)]);
    let static_catalog = static_projection(&state, None).unwrap();
    assert_eq!(static_catalog.relation_coverage(), CatalogCoverage::Partial);

    let supplement = supplement_from_file(&state, None, &root, "catalog.json", &FsSources).unwrap();
    let db = supplement.project(CatalogTreatment::Database).unwrap();
    assert_eq!(db.coverage(), CatalogCoverage::Complete);
    assert_eq!(db.relation_coverage(), CatalogCoverage::Complete);

    for treatment in [CatalogTreatment::Sql, CatalogTreatment::Skip] {
        let catalog = supplement.project(treatment).unwrap();
        assert_eq!(catalog.relation_coverage(), catalog.coverage());
    }
    let observed = supplement.project_observed().unwrap().unwrap();
    assert_eq!(observed.relation_coverage(), observed.coverage());
}

#[test]
fn contradictory_default_partition_flags_fail_saved_catalog_loading() {
    let root = fixture_root().join("foreign-partition");
    let migration = std::fs::read_to_string(root.join("do-table-rollback.sql")).unwrap();
    let facts = extract_migration_facts(&migration);
    let replay = SchemaState::from_named_files(&[("do-table-rollback.sql", &facts)]);
    for state in [SchemaState::default(), replay] {
        let result = load_saved_projection(
            &state,
            Some("public"),
            &root,
            "contradictory-default-partition.json",
            &FsSources,
        );
        let error = result
            .err()
            .expect("contradictory partition flags")
            .to_string();
        assert!(
            error.contains("contradictory partition flags for dropped_events"),
            "{error}"
        );
    }
}

#[test]
fn explicit_default_leaf_claims_are_checked_against_retained_topology() {
    let root = fixture_root();
    let result = load_saved_projection(
        &SchemaState::default(),
        Some("public"),
        &root,
        "default-only-explicit-retained-branch.json",
        &FsSources,
    );
    let error = result
        .err()
        .expect("contradictory retained partition topology")
        .to_string();
    assert!(
        error.contains(
            "defaultLeafOnly true for events contradicted by retained partition topology"
        ),
        "{error}"
    );

    load_saved_projection(
        &SchemaState::default(),
        Some("public"),
        &root,
        "default-only-explicit-omitted-child.json",
        &FsSources,
    )
    .expect("omitted children do not contradict an explicit sole-leaf claim");
}

#[test]
fn explicit_default_leaf_counts_include_retained_and_omitted_children() {
    let root = fixture_root();
    let state = SchemaState::default();
    let load = |name| load_saved_projection(&state, Some("public"), &root, name, &FsSources);
    load("default-only-explicit-one-omitted.json").expect("one omitted leaf is consistent");
    let error = load("default-only-explicit-retained-and-omitted.json")
        .err()
        .expect("a retained leaf and an omitted leaf contradict a sole leaf")
        .to_string();
    assert!(error.contains("omittedPartitionLeaves"), "{error}");
}
