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
    let database_categories = super::database(&state, &sql_snap, &observed, Some("public"));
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
