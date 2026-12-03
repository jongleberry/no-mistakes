use super::{fixture_dir, load_sql_files};
use no_mistakes_postgres_sql::{SchemaCoverageCategory as Category, SchemaState};

fn replay(file: &str) -> SchemaState {
    let files = load_sql_files(&fixture_dir("edge-cases"), &[file]);
    SchemaState::from_named_files(&[(file, &files[0].1)])
}

#[test]
fn dependency_uncertainty_preserves_unrelated_indexes() {
    let state = replay("coverage_dependencies.sql");
    let owner = state.relation("public", "owner_table").unwrap();
    assert!(owner.check_constraints["owner_counter_positive"].validated);
    for category in [Category::Columns, Category::Constraints, Category::Indexes] {
        assert!(!state
            .coverage("public", "owner_table", category)
            .unwrap()
            .is_proven());
    }
    assert!(!state
        .coverage("public", "key_child", Category::Constraints)
        .unwrap()
        .is_proven());
    assert!(state
        .coverage("public", "key_parent", Category::Constraints)
        .unwrap()
        .is_proven());
    assert!(state
        .coverage("public", "index_control", Category::Indexes)
        .unwrap()
        .is_proven());
    assert!(state
        .opaque_statements
        .iter()
        .any(|item| item.reason.contains("unnamed expression index")));
    assert!(state
        .sequences
        .contains_key(&("public".into(), "owner_table_seq_id_seq".into())));
    assert_eq!(state.sequences.len(), 1);
}

#[test]
fn mutations_survive_discard_and_unknown_table_cascade() {
    let state = replay("coverage_replay_defaults.sql");
    let accounts = state.relation("public", "accounts").unwrap();
    assert_eq!(accounts.columns.len(), 2);
    assert!(accounts.columns[0].identity.is_some());
    assert!(!accounts.columns[1].nullable);
    assert_eq!(accounts.columns[1].data_type, "text");
    assert_eq!(
        accounts.columns[1].default_expression.as_deref(),
        Some("'ready'")
    );
    assert!(state.relation("pg_temp", "temp_before_discard").is_none());
    assert!(state.relation("public", "after_discard").is_some());
    assert_eq!(
        state.relation("public", "part_child").unwrap().partition_of,
        Some(("public".into(), "part_parent".into()))
    );
    assert!(state
        .opaque_statements
        .iter()
        .any(|item| item.target.is_none() && item.reason.contains("DROP TABLE CASCADE")));
}

#[test]
fn schema_qualified_sequence_ownership_survives_pg_dump_owner_statements() {
    let state = replay("coverage_sequence_ownership.sql");
    assert!(
        state.opaque_statements.is_empty(),
        "{:?}",
        state.opaque_statements
    );
    assert_eq!(
        state.sequences[&("seq_scope".into(), "counter_seq".into())].owned_by,
        Some(("seq_scope".into(), "counters".into(), "other_id".into()))
    );
    let counters = state.relation("seq_scope", "counters").unwrap();
    assert!(counters.indexes.is_empty());
    let identity = state.relation("seq_scope", "explicit_identity").unwrap();
    assert_eq!(
        identity.columns[0].identity,
        Some(no_mistakes_postgres_sql::SchemaIdentityKind::Always)
    );
}

#[test]
fn conditional_schema_changes_keep_their_target_and_withhold_effects() {
    let state = replay("coverage_conditional_events.sql");
    let table = state.relation("public", "contingent").unwrap();
    assert!(table.columns[0].nullable);
    assert!(table.columns[0].identity.is_none());
    assert!(!table.check_constraints["positive"].validated);
    assert!(table.unique_constraints.is_empty());
    assert!(table.indexes.is_empty());
    assert!(table.comment.is_none());
    assert!(table.columns[1].comment.is_none());
    assert_eq!(state.opaque_statements.len(), 7);
    assert!(state.opaque_statements.iter().all(|item| item
        .target
        .as_ref()
        .is_some_and(|(schema, name)| schema == "public" && name == "contingent")));
    assert!(state
        .relation("public", "retained")
        .unwrap()
        .coverage
        .all_proven());
}
