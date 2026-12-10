use super::{has_uncertain_sequence_names, SchemaState};

#[test]
fn replay_generated_sequence_names_indexes_only_uncertain_names() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/edge-cases/final_generated_sequence_names.sql"
    ));
    let facts = crate::migration::extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("migration.sql", &facts)]);

    assert_eq!(state.sequences.len(), 33);
    assert!(!has_uncertain_sequence_names(&state, "public"));
    assert!(has_uncertain_sequence_names(&state, "staging"));
    assert_eq!(
        state
            .uncertain_sequence_names
            .into_iter()
            .collect::<Vec<_>>(),
        [("staging".into(), "second_items_id_seq".into())]
    );
}
