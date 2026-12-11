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
