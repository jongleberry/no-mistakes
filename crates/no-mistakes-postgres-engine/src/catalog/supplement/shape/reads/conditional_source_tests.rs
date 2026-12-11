use super::{recovered_definition, Snapshot};
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};

#[test]
fn recovered_definition_respects_the_first_definite_source() {
    let migration = "view-output-conditional-binding.sql";
    let facts = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/ddl-auxiliary-replay/view-output-conditional-binding.sql"
    )));
    let state = SchemaState::from_named_files(&[(migration, &facts)]);
    let relation = state.relation("public", "unqualified_event_ids").unwrap();
    let view = relation.view.as_ref().unwrap();
    let snapshot: Snapshot = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/view-source-conditional-candidates.json"
    )))
    .unwrap();

    for (source, reachable) in [("audit", false), ("archive", true), ("public", true)] {
        let definition = &snapshot.views[source].definition;
        assert_eq!(
            recovered_definition(view, relation, definition, &snapshot).is_some(),
            reachable,
            "{source}"
        );
    }
}
