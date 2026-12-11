use super::super::{
    skip::SkippedObjects, supplement_from_value, CatalogConflict, CatalogTreatment,
};
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaCoverageCategory, SchemaState};

#[test]
fn skip_treatment_tracks_composite_pk_fk_qualified_checks_and_partitions() {
    let sql = "
        CREATE TABLE parents (id integer PRIMARY KEY);
        CREATE TABLE items (
            id bigint,
            tenant_id integer,
            code text,
            other integer,
            PRIMARY KEY (id, tenant_id),
            UNIQUE (id, code),
            FOREIGN KEY (id, tenant_id) REFERENCES parents (id, id),
            CONSTRAINT items_qualified_chk CHECK (items.id > 0 AND items.other > 0)
        );
        CREATE TABLE part_col (
            id bigint,
            created_at date
        ) PARTITION BY RANGE (id);
        CREATE TABLE part_expr (
            id bigint,
            created_at date
        ) PARTITION BY RANGE (date_trunc('day', created_at));
    ";
    let db_sql = sql.replacen("id bigint", "id integer", 3);
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let db_facts = extract_migration_facts(&db_sql);
    let db_state = SchemaState::from_named_files(&[("01.sql", &db_facts)]);
    let mut snapshot = crate::catalog::from_state::snapshot_from_state(&db_state, Some("public"));
    snapshot
        .tables
        .get_mut("part_expr")
        .unwrap()
        .physical_partition = Some(crate::catalog::snapshot::SnapshotPartition {
        key: "RANGE (date_trunc('day', created_at))".into(),
        default_only: None,
        ..Default::default()
    });
    let result = super::merge::merge(
        &state,
        Some("public"),
        "catalog.json".into(),
        snapshot,
        Default::default(),
    )
    .unwrap();
    let sql_cat = result.project(CatalogTreatment::Sql).unwrap();
    assert!(sql_cat.skipped().is_empty());

    let skipped = result.project(CatalogTreatment::Skip).unwrap();
    let s = skipped.skipped();
    assert!(!s.is_empty());
    assert!(s.has_column("items", "id"));
    assert!(s.dropped_primary_key("items"));
    assert!(s.dropped_primary_key_column("items", "tenant_id"));
    assert!(s.dropped_foreign_key("items", "tenant_id"));
    assert!(s.dropped_check_for_column("items", "other"));
    assert!(s.dropped_partition("part_col"));
    assert!(!s.dropped_partition("part_expr"));
    assert!(skipped.table("part_expr").unwrap().partition_key.is_some());

    let expr_sql = "
        CREATE TABLE part_expr_hit (id bigint, created_at date) PARTITION BY RANGE (date_trunc('day', id));
    ";
    let expr_facts = extract_migration_facts(expr_sql);
    let expr_state = SchemaState::from_named_files(&[("01.sql", &expr_facts)]);
    let expr_res = supplement_from_value(
        &expr_state,
        Some("public"),
        serde_json::json!({
            "coverage": "complete",
            "formatVersion": 2,
            "schema": "public",
            "tables": {
                "part_expr_hit": {
                    "relationKind": "partitioned table",
                    "columns": {
                        "id": {"dataType": "integer", "nullable": true, "ordinalPosition": 1},
                        "created_at": {"dataType": "date", "nullable": true, "ordinalPosition": 2}
                    },
                    "physicalPartition": {"key": "RANGE (date_trunc('day', id))"}
                }
            }
        }),
    )
    .unwrap();
    let expr_skip = expr_res.project(CatalogTreatment::Skip).unwrap();
    assert!(expr_skip.skipped().dropped_partition("part_expr_hit"));

    let mut snap = crate::catalog::from_state::snapshot_from_state(&expr_state, Some("public"));
    let mut snap_expr = snap.clone();
    let table = snap.tables.get_mut("part_expr_hit").unwrap();
    table.check_constraints.insert(
        "bad".into(),
        crate::catalog::snapshot::SnapshotCheck {
            definition: "CHECK (((".into(),
            validated: true,
        },
    );
    table.physical_partition = Some(crate::catalog::snapshot::SnapshotPartition {
        key: "INVALID (((".into(),
        default_only: None,
        ..Default::default()
    });
    let mut skipped_objects = SkippedObjects::default();
    skipped_objects.record(
        "part_expr_hit",
        &[CatalogConflict {
            object: "column:public.part_expr_hit.id".into(),
            relation: "public.part_expr_hit".into(),
            category: Some(SchemaCoverageCategory::Columns),
            migration: crate::SchemaProvenance::new("01.sql", 1),
            field: "dataType",
            migration_value: serde_json::json!("bigint"),
            catalog_value: serde_json::json!("integer"),
        }],
    );
    let applied = skipped_objects.apply(&mut snap);
    assert!(applied.dropped_check_for_column("part_expr_hit", "any"));
    assert!(applied.dropped_partition("part_expr_hit"));

    assert!(crate::catalog::partition::parse_partition_key("RANGE ((1 +))").is_ok());
    assert!(crate::catalog::parse_postgres_expression("(1 +)").is_none());
    let expr_table = snap_expr.tables.get_mut("part_expr_hit").unwrap();
    expr_table.check_constraints.insert(
        "qualified".into(),
        crate::catalog::snapshot::SnapshotCheck {
            definition: "CHECK (part_expr_hit.id > 0 AND part_expr_hit.created_at IS NOT NULL)"
                .into(),
            validated: true,
        },
    );
    expr_table.physical_partition = Some(crate::catalog::snapshot::SnapshotPartition {
        key: "RANGE ((1 +))".into(),
        default_only: None,
        ..Default::default()
    });
    let applied_expr = skipped_objects.apply(&mut snap_expr);
    assert!(applied_expr.dropped_check_for_column("part_expr_hit", "created_at"));
    assert!(!applied_expr.dropped_check_for_column("part_expr_hit", "unrelated"));
    assert!(applied_expr.dropped_partition("part_expr_hit"));
}

#[test]
fn skipped_view_does_not_acquire_runtime_template_columns() {
    use crate::catalog::runtime_tables::{RuntimeTableDeclaration, RuntimeTablePatterns};
    use crate::catalog::supplement::static_query_projection;
    use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};
    let sql = include_str!(concat!(env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/postgres-idempotent-guards/fixture/review-omitted-bounds.sql"));
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("review-omitted-bounds.sql", &facts)]);
    let mut catalog = static_query_projection(
        &state,
        Some("public"),
        [("public".into(), "reader_view".into())].into(),
    )
    .unwrap();
    let patterns = RuntimeTablePatterns::compile(&[RuntimeTableDeclaration {
        pattern: "public[.](reader_view|runtime_reader)".into(),
        template: "readers".into(),
    }])
    .unwrap();
    catalog.bind_runtime_tables(&patterns);
    assert!(catalog.relation_columns("public.runtime_reader").is_some());
    assert!(catalog.relation_columns("public.reader_view").is_none());
}
