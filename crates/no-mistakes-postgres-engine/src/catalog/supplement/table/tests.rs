use crate::catalog::snapshot::{SnapshotTable, SnapshotView};
use crate::catalog::supplement::{supplement_from_value, CatalogTreatment};
use crate::SchemaState;
use no_mistakes_postgres_sql::{
    extract_migration_facts, SchemaCoverageCategory as Category, SchemaRelation,
};

#[test]
fn table_merge_derives_sql_columns_from_baseline_and_honors_omitted_leaf_count() {
    let sql = "
        CREATE TABLE parent_events (id bigint, created_at timestamptz) PARTITION BY RANGE (created_at);
        CREATE TABLE events_2025 PARTITION OF parent_events FOR VALUES FROM ('2025-01-01') TO ('2026-01-01');
    ";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let leaf: &SchemaRelation = state.relation("public", "events_2025").unwrap();
    assert!(!super::catalog_omits_partition_leaf(leaf, Some(0)));
    assert!(super::catalog_omits_partition_leaf(leaf, Some(1)));

    let result = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "parent_events": {
                    "relationKind": "partitioned table",
                    "columns": {
                        "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 },
                        "created_at": { "dataType": "timestamptz", "nullable": true, "ordinalPosition": 2 }
                    },
                    "omittedPartitionLeaves": 0
                }
            }
        }),
    )
    .unwrap();
    assert!(
        result
            .conflicts
            .iter()
            .any(|c| c.field == "relationKind" && c.object == "table:public.events_2025"),
        "{:?}",
        result.conflicts
    );

    let single_sql = "CREATE TABLE items (id bigint PRIMARY KEY);";
    let single_state =
        SchemaState::from_named_files(&[("01.sql", &extract_migration_facts(single_sql))]);
    let mut baseline = SnapshotTable {
        relation_kind: "table".to_owned(),
        columns: Some(Default::default()),
        ..Default::default()
    };
    let candidate = SnapshotTable {
        relation_kind: "table".to_owned(),
        columns: None,
        ..Default::default()
    };
    let mut conflicts = Vec::new();
    let available = super::merge(
        single_state.relation("public", "items").unwrap(),
        &mut baseline,
        Some(&candidate),
        None,
        (Some("public"), Some("public")),
        false,
        &mut conflicts,
    );
    assert!(available.contains(&Category::Columns));
    assert!(!conflicts.is_empty());
}

#[test]
fn relation_kind_mismatch_preserves_proven_sql_coverage_without_database_index_state() {
    let sql = "CREATE TABLE widgets (id bigint PRIMARY KEY);";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let result = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "views": {
                "widgets": { "definition": "SELECT 1 AS id" }
            }
        }),
    )
    .unwrap();
    assert!(
        result
            .conflicts
            .iter()
            .any(|c| c.field == "relationKind" && c.object == "table:public.widgets"),
        "{:?}",
        result.conflicts
    );
    assert!(result.has_complete_category(Category::Columns));
    assert!(result.has_complete_category(Category::Constraints));
    assert!(result.has_complete_category(Category::Indexes));
    assert!(!result.has_database_index_state("widgets"));
    let catalog = result.project(CatalogTreatment::Sql).unwrap();
    assert_eq!(
        catalog.table("widgets").unwrap().relation_kind,
        crate::catalog::RelationKind::Table
    );

    let view = SnapshotView {
        definition: "SELECT 1".to_owned(),
        ..Default::default()
    };
    let mut baseline = SnapshotTable {
        relation_kind: "table".to_owned(),
        ..Default::default()
    };
    let mut conflicts = Vec::new();
    let mismatch_avail = super::merge(
        state.relation("public", "widgets").unwrap(),
        &mut baseline,
        None,
        Some(&view),
        (Some("public"), Some("public")),
        false,
        &mut conflicts,
    );
    assert!(mismatch_avail.contains(&Category::Columns));
}

#[test]
fn cross_schema_partition_leaf_ignores_same_named_in_scope_parent_omitted_count() {
    let sql = "
        CREATE SCHEMA audit;
        CREATE TABLE audit.p (id bigint, created_at timestamptz) PARTITION BY RANGE (created_at);
        CREATE TABLE public.p (id bigint, created_at timestamptz) PARTITION BY RANGE (created_at);
        CREATE TABLE public.child PARTITION OF audit.p FOR VALUES FROM ('2025-01-01') TO ('2026-01-01');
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
                "p": {
                    "relationKind": "partitioned table",
                    "columns": {
                        "id": { "dataType": "bigint", "nullable": true, "ordinalPosition": 1 },
                        "created_at": { "dataType": "timestamp with time zone", "nullable": true, "ordinalPosition": 2 }
                    },
                    "rowSecurity": { "enabled": false, "forced": false, "policies": {} },
                    "hasDescendants": false,
                    "omittedPartitionLeaves": 0,
                    "physicalPartition": { "key": "RANGE (created_at)", "defaultOnly": false }
                }
            }
        }),
    )
    .unwrap();
    assert!(
        !result
            .conflicts
            .iter()
            .any(|c| c.field == "relationKind" && c.object == "table:public.child"),
        "{:?}",
        result.conflicts
    );
    let database = result.project(CatalogTreatment::Database).unwrap();
    assert!(
        database.table("child").is_some(),
        "public.child should remain in the database projection"
    );
}
