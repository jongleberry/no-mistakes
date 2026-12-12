use super::collect;
use no_mistakes_postgres_engine::catalog::supplement::migration_shape_projection;
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};

#[test]
fn materialized_view_parse_failure_names_its_migration() {
    let path = "unproven-materialized-view.sql";
    let facts = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/ddl-auxiliary-replay/unproven-materialized-view.sql"
    )));
    let state = SchemaState::from_named_files(&[(path, &facts)]);
    let catalog = migration_shape_projection(&state, Some("public"), None).unwrap();
    let error = collect(&catalog).unwrap_err();
    assert_eq!(
        error.to_string(),
        "unproven-materialized-view.sql:2: materialized-view:event_magnitudes: write-only columns cannot be checked because replay could not prove this view definition"
    );
}

thread_local! {
    pub(super) static READ_SCANS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[test]
fn recovered_view_reuses_direct_reads() {
    use no_mistakes_postgres_engine::catalog::supplement::supplement_from_value;

    let migration = "named-argument-view-reads.sql";
    let facts = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/named-argument-view-reads.sql"
    )));
    let state = SchemaState::from_named_files(&[(migration, &facts)]);
    let schema = Some("public");
    let value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/named-argument-view-reads.json"
    )))
    .unwrap();
    let live = supplement_from_value(&state, schema, value).unwrap();
    let catalog = migration_shape_projection(&state, schema, Some(&live)).unwrap();
    assert_eq!(catalog.view_definition_gaps().count(), 0);
    READ_SCANS.set(0);
    let reads = collect(&catalog).unwrap();
    assert_eq!(reads.columns, ["duration".into()].into());
    assert_eq!(READ_SCANS.get(), 0, "unexpected additional view read scans");
}
