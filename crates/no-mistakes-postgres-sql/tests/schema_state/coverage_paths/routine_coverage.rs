use super::{fixture_dir, load_sql_files, SchemaState};

#[test]
fn uncertain_function_cascade_withholds_partition_scope() {
    let state = replay("routine_partition_expression_cascade.sql");
    let partitioned = state.relation("public", "uncertain_partition_key").unwrap();
    assert!(!partitioned.coverage.partitions.is_proven());
    assert!(!partitioned.coverage.columns.is_proven());
    assert!(!partitioned.coverage.indexes.is_proven());
    let retained = state.relation("public", "retained_after_cascade").unwrap();
    assert!(retained.coverage.all_proven());
}

#[test]
fn skipped_function_drop_keeps_the_trigger_as_a_candidate() {
    let state = replay("routine_cascade_evidence.sql");
    let triggered = state.relation("public", "affected_trigger").unwrap();
    assert!(triggered.triggers.contains_key("affected_trigger"));
    assert!(!triggered.coverage.triggers.is_proven());
    assert!(state.functions.iter().any(|(key, routine)| {
        key.name == "affected_trigger_fn" && !routine.has_proven_identity()
    }));
    assert!(!state
        .enums
        .contains_key(&("public".into(), "no_dependents".into())));
}

#[test]
fn enum_label_renames_after_conditional_label_changes_stay_uncertain() {
    let state = replay("routine_cascade_evidence.sql");
    for name in ["rename_when_known", "rename_after_move"] {
        assert!(!state.enums[&("public".into(), name.into())].has_proven_values());
    }
}

#[test]
fn catalog_type_aliases_and_bigint_literals_match_routine_identities() {
    let state = replay("routine_type_signatures.sql");
    for (name, data_type) in [
        ("system_character", "\"char\"[]"),
        ("system_bits", "bit varying"),
        ("system_clock", "time without time zone"),
        ("system_date_time", "timestamp without time zone"),
    ] {
        assert!(
            state.functions.iter().any(|(key, routine)| {
                key.name == name
                    && key.argument_types == [data_type]
                    && routine.has_proven_identity()
            }),
            "{name}"
        );
    }
    for view in ["wide_integer_expression", "typed_integer_expression"] {
        assert!(state.relation("public", view).is_none(), "{view}");
    }
    assert!(state
        .relation("public", "current_role_expression")
        .is_some());

    let table = state.relation("public", "variable_bit_example").unwrap();
    assert_eq!(table.columns[0].data_type, "bit varying");
    assert_eq!(table.columns[1].data_type, "character varying");
    assert_eq!(table.columns[2].data_type, "bigint");
}

fn replay(fixture: &str) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &[fixture]);
    SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)])
}

#[test]
fn conditional_local_path_withholds_both_enum_candidates_until_commit() {
    let state = replay("routine_cascade_evidence.sql");
    for schema in ["public", "alternate_routines"] {
        assert!(
            !state.enums[&(schema.into(), "conditional_path_labels".into())].has_proven_values()
        );
    }
    assert!(state.enums[&("public".into(), "later_visible_labels".into())].has_proven_values());
}

#[test]
fn skipping_an_external_function_drop_withholds_local_dependents() {
    let state = replay("routine_cascade_partial_history.sql");
    for (name, proven) in [
        ("depends_on_external", false),
        ("independent_routine", true),
    ] {
        assert!(
            state.functions.iter().any(|(key, routine)| {
                key.name == name && routine.has_proven_identity() == proven
            }),
            "{name}"
        );
    }
    let view = state.relation("public", "depends_on_local").unwrap();
    assert!(!view.view.as_ref().unwrap().has_proven_definition());
    let index = &state.relation("public", "earlier").unwrap().indexes["earlier_id_idx"];
    assert_eq!(index.comment.as_deref(), Some("managed index"));
    let sequence = &state.sequences[&("public".into(), "earlier_id_seq".into())];
    assert_eq!(sequence.comment.as_deref(), Some("managed sequence"));
}
