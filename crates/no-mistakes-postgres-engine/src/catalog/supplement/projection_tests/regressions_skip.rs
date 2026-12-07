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
    });
    let applied_expr = skipped_objects.apply(&mut snap_expr);
    assert!(applied_expr.dropped_check_for_column("part_expr_hit", "created_at"));
    assert!(!applied_expr.dropped_check_for_column("part_expr_hit", "unrelated"));
    assert!(applied_expr.dropped_partition("part_expr_hit"));
}

#[test]
fn project_observed_and_skip_stay_complete_across_uncatalogued_tables() {
    let exact_facts = extract_migration_facts("CREATE TABLE accounts (id integer PRIMARY KEY);");
    let exact_state = SchemaState::from_named_files(&[("01.sql", &exact_facts)]);
    let exact_snap = crate::catalog::from_state::snapshot_from_state(&exact_state, Some("public"));
    let m = |st, snap| {
        super::merge::merge(
            st,
            Some("public"),
            "c.json".into(),
            snap,
            Default::default(),
        )
        .unwrap()
    };
    assert!(m(&exact_state, exact_snap.clone())
        .project_observed()
        .is_none());

    let sql = "CREATE TABLE accounts (id integer PRIMARY KEY); CREATE TABLE invoices (id integer); CREATE TABLE opaque AS SELECT id FROM invoices; DROP TYPE old CASCADE;";
    let state = SchemaState::from_named_files(&[("01.sql", &extract_migration_facts(sql))]);
    let res = m(&state, exact_snap);
    let observed = res.project_observed().unwrap().unwrap();
    assert_eq!(observed.coverage(), crate::CatalogCoverage::Complete);
    assert!(observed.table("accounts").is_some() && observed.table("invoices").is_none());
    assert!(res.has_complete_observed_category(SchemaCoverageCategory::Columns));
    assert!(res.has_complete_observed_index_state());
    assert_eq!(
        res.project(CatalogTreatment::Skip).unwrap().coverage(),
        crate::CatalogCoverage::Complete
    );
    assert!(res.has_complete_skip_category(SchemaCoverageCategory::Columns));
    assert!(res.has_complete_skip_index_state());

    let opq = "CREATE TABLE accounts (id integer PRIMARY KEY); CREATE TABLE invoices (id integer); INSERT INTO accounts SELECT 1 ON CONFLICT DO NOTHING; DO $$ BEGIN EXECUTE 'SELECT 1 FROM accounts'; END $$;";
    let opq_state = SchemaState::from_named_files(&[("01.sql", &extract_migration_facts(opq))]);
    let mut cat_snap =
        crate::catalog::from_state::snapshot_from_state(&exact_state, Some("public"));
    cat_snap.tables.insert(
        "extra".into(),
        crate::catalog::snapshot::SnapshotTable::default(),
    );
    let partial = m(&opq_state, cat_snap);
    assert!(!partial.has_complete_observed_category(SchemaCoverageCategory::Columns));
    assert!(!partial.has_complete_skip_category(SchemaCoverageCategory::Columns));
}
