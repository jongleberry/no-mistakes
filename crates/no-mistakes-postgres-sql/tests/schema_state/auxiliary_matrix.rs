use super::*;

#[path = "auxiliary_extract_boundaries.rs"]
mod auxiliary_extract_boundaries;

#[test]
fn dropping_an_enum_can_remove_views_with_typed_outputs_during_column_cascade() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-auxiliary-replay"),
        &[
            "drop-view-output-enum.sql",
            "drop-view-output-enum_cascade.sql",
        ],
    );
    let before = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let typed = before.relation("public", "widget_states").unwrap();
    assert!(typed.coverage.columns.is_proven());
    assert_eq!(typed.columns[0].data_type, "widget_state");
    let state = SchemaState::from_named_files(&[
        (&loaded[0].0, &loaded[0].1),
        (&loaded[1].0, &loaded[1].1),
    ]);
    assert!(state.relation("public", "widget_states").is_none());
    assert!(state.relation("public", "displayed_states").is_none());
    let table = state.relation("public", "widgets").unwrap();
    assert_eq!(table.columns.len(), 1);
    assert_eq!(table.columns[0].name, "id");
}

#[test]
fn replacing_a_view_preserves_uncertainty_about_existing_triggers() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-auxiliary-replay"),
        &["replaced_external_trigger.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let relation = state.relation("public", "replaced_external_view").unwrap();
    assert!(!relation.coverage.triggers.is_proven());
    assert!(relation.view.as_ref().unwrap().definition.contains('1'));
}

#[test]
fn enum_array_and_output_types_survive_replacement_and_drive_cascade() {
    let root = fixture_dir("ddl-auxiliary-replay");
    let loaded = load_sql_files(&root, &["1_function_contracts.sql", "2_drop_contracts.sql"]);
    let before = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let phase = &before.enums[&("routine_example".into(), "phase".into())];
    assert_eq!(phase.values, ["queued", "active", "done"]);
    let (key, rows) = before
        .functions
        .iter()
        .find(|(key, _)| key.name == "phase_rows")
        .unwrap();
    assert_eq!(key.argument_types, ["routine_example.phase[]"]);
    assert_eq!(rows.comment.as_deref(), Some("Expands an enum array"));
    assert!(rows.returns_set);
    let (_, value) = before
        .functions
        .iter()
        .find(|(key, _)| key.name == "phase_value")
        .unwrap();
    assert_eq!(value.arguments[0].mode.as_deref(), Some("OUT"));
    let (key, table_phase) = before
        .functions
        .iter()
        .find(|(key, _)| key.name == "table_phase")
        .unwrap();
    assert!(key.argument_types.is_empty());
    assert!(table_phase.returns_set);
    let score = before
        .functions
        .iter()
        .find(|(key, _)| {
            key.schema == "routine_example"
                && key.name == "score"
                && key.argument_types == ["integer"]
        })
        .unwrap()
        .1;
    assert_eq!(score.comment.as_deref(), Some("Integer contract"));
    assert!(score.body.as_deref().unwrap().contains("input + 1"));
    assert!(
        before.opaque_statements.is_empty(),
        "{:?}",
        before.opaque_statements
    );

    let after = SchemaState::from_named_files(&[
        (&loaded[0].0, &loaded[0].1),
        (&loaded[1].0, &loaded[1].1),
    ]);
    assert!(after.enums.is_empty());
    assert_eq!(
        after
            .functions
            .keys()
            .map(|key| (
                key.schema.as_str(),
                key.name.as_str(),
                key.argument_types[0].as_str()
            ))
            .collect::<Vec<_>>(),
        [
            ("public", "score", "integer"),
            ("routine_example", "score", "integer")
        ]
    );
    assert!(after
        .relation("routine_example", "disposable_view")
        .is_none());
    let view = after
        .relation("routine_example", "scored_view")
        .unwrap()
        .view
        .as_ref()
        .unwrap();
    assert!(!view.dependencies_complete);
    let defaults = after
        .relation("routine_example", "scored_defaults")
        .unwrap();
    assert!(defaults.columns[0].default_expression.is_some());
    assert!(!defaults.coverage.columns.is_proven());
    let other = after
        .relation("routine_example", "different_scores")
        .unwrap();
    assert!(other.columns[0].default_expression.is_some());
    assert!(other.coverage.all_proven());
    assert!(after
        .relation("routine_example", "independent")
        .unwrap()
        .coverage
        .all_proven());
}

include!("auxiliary_matrix/view_replacement_and_drops.rs");

include!("auxiliary_matrix/triggers_and_routines.rs");
