use super::super::{merge, CatalogTreatment};
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaCoverageCategory, SchemaState};

#[test]
fn omitted_index_liveness_keeps_withheld_static_state() {
    let sql = "CREATE TABLE public.items (id integer, email text); CREATE UNIQUE INDEX items_email_idx ON public.items (email);";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let mut snapshot = crate::catalog::from_state::snapshot_from_state(&state, Some("public"));
    let supplied = snapshot
        .tables
        .get_mut("items")
        .unwrap()
        .indexes
        .get_mut("items_email_idx")
        .unwrap();
    supplied.valid = true;
    supplied.ready = true;
    supplied.live = None;

    let result = merge::merge(
        &state,
        Some("public"),
        "catalog.json".into(),
        snapshot,
        Default::default(),
    )
    .unwrap();
    assert_eq!(
        result.sql.tables["items"].indexes["items_email_idx"].live,
        Some(false)
    );
    let catalog = result.project(CatalogTreatment::Sql).unwrap();
    let index = &catalog.table("items").unwrap().indexes[0];
    assert!(index.valid && index.ready && !index.live);
}

#[test]
fn out_of_scope_opaque_index_keeps_public_index_coverage() {
    let facts = extract_migration_facts(
        "CREATE TABLE public.items (id integer PRIMARY KEY); CREATE TABLE audit.events (id integer); CREATE INDEX ON audit.events (id);",
    );
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let public_facts =
        extract_migration_facts("CREATE TABLE public.items (id integer PRIMARY KEY);");
    let public_state = SchemaState::from_named_files(&[("01.sql", &public_facts)]);
    let snapshot = crate::catalog::from_state::snapshot_from_state(&public_state, Some("public"));

    let result = merge::merge(
        &state,
        Some("public"),
        "catalog.json".into(),
        snapshot,
        Default::default(),
    )
    .unwrap();
    assert!(result.has_complete_category(SchemaCoverageCategory::Indexes));
    assert_eq!(
        result
            .project(CatalogTreatment::Database)
            .unwrap()
            .coverage(),
        crate::CatalogCoverage::Complete
    );
}

#[test]
fn unknown_partition_fallback_preserves_migration_relation_kind() {
    let facts = extract_migration_facts(
        "CREATE TABLE public.logs (id integer, created_at date) PARTITION BY RANGE (created_at); ALTER TABLE public.logs ATTACH PARTITION public.missing_leaf FOR VALUES FROM ('2025-01-01') TO ('2025-02-01');",
    );
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let stale_facts =
        extract_migration_facts("CREATE TABLE public.logs (id integer, created_at date);");
    let stale_state = SchemaState::from_named_files(&[("01.sql", &stale_facts)]);
    let snapshot = crate::catalog::from_state::snapshot_from_state(&stale_state, Some("public"));

    let result = merge::merge(
        &state,
        Some("public"),
        "catalog.json".into(),
        snapshot,
        Default::default(),
    )
    .unwrap();
    assert!(
        result
            .conflicts
            .iter()
            .any(|conflict| conflict.object == "table:public.logs"
                && conflict.field == "relationKind")
    );
    assert_eq!(result.sql.tables["logs"].relation_kind, "partitioned table");
}
