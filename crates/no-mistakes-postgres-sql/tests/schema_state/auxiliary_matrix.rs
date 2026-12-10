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

#[test]
fn view_replacement_keeps_comments_and_subquery_dependencies_stay_uncertain() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-auxiliary-replay"),
        &["view_definition_paths.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let retained = state.relation("public", "retained_view").unwrap();
    assert_eq!(retained.comment.as_deref(), Some("Persistent view comment"));
    assert_eq!(retained.comment_provenance.as_ref().unwrap().line, 3);
    assert!(retained
        .view
        .as_ref()
        .unwrap()
        .definition
        .contains("id + 1"));
    assert!(retained.view.as_ref().unwrap().dependencies_complete);
    assert!(retained.triggers.contains_key("retain_trigger"));
    assert!(state.relation("pg_temp", "retained_view").is_none());
    assert!(state.relation("pg_temp", "session_view").is_none());
    assert!(state.relation("public", "session_view").is_none());
    assert!(
        state
            .relation("public", "direct_view")
            .unwrap()
            .view
            .as_ref()
            .unwrap()
            .dependencies_complete
    );
    for name in ["direct_deleted", "transitive_deleted"] {
        assert!(state.relation("public", name).is_none(), "{name}");
    }
    for name in ["subquery_view", "set_view", "repeated_source_view"] {
        let relation = state.relation("public", name).unwrap();
        assert!(
            !relation.view.as_ref().unwrap().has_proven_definition(),
            "{name}"
        );
        assert!(!relation.coverage.indexes.is_proven(), "{name}");
    }
    let builtin = state.relation("public", "builtin_abs").unwrap();
    assert!(!builtin.view.as_ref().unwrap().has_proven_definition());
}

#[test]
fn unresolved_cascading_drops_keep_provenance_separate_from_restrict_drops() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-auxiliary-replay"),
        &["unresolved_drops.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let unknown: Vec<_> = state
        .opaque_statements
        .iter()
        .map(|entry| (entry.line, entry.target.as_ref()))
        .collect();
    assert_eq!(unknown, [(8, None), (9, None), (10, None)]);
    let before = state.relation("public", "before_external_drops").unwrap();
    assert!(!before.coverage.columns.is_proven());
    assert!(!before.coverage.triggers.is_proven());
    assert!(!before.coverage.rls.is_proven());
    let unresolved = state.relation("public", "unresolved_source").unwrap();
    assert!(!unresolved.view.as_ref().unwrap().dependencies_complete);
    assert!(state
        .relation("public", "after_external_drops")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn dropping_a_column_with_a_positional_view_alias_withholds_the_definition() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-parser-review"),
        &["view_column_aliases.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let alias = state.relation("public", "renamed_input").unwrap();
    assert!(!alias.view.as_ref().unwrap().has_proven_definition());
    let unaffected = state.relation("public", "unchanged_input").unwrap();
    assert!(unaffected.view.as_ref().unwrap().has_proven_definition());
}

#[test]
fn replayed_trigger_and_policy_comments_support_postgres_literal_forms() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-parser-review"),
        &["object_comment_literals.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let subject = state.relation("public", "comment_subject").unwrap();
    assert_eq!(
        subject.triggers["dollar_trigger"].comment.as_deref(),
        Some("Dollar-quoted trigger")
    );
    assert_eq!(
        subject.triggers["joined_trigger"].comment.as_deref(),
        Some("Joined trigger")
    );
    assert_eq!(
        subject.policies["dollar_policy"].comment.as_deref(),
        Some("Dollar-quoted policy")
    );
    assert_eq!(
        subject.policies["joined_policy"].comment.as_deref(),
        Some("Joined policy")
    );
}

#[test]
fn quoted_negative_trigger_arguments_replay_and_unquoted_negative_arguments_fail() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-parser-review"),
        &["1_trigger_arguments.sql", "2_invalid_trigger.sql"],
    );
    let state = SchemaState::from_named_files(&[
        (&loaded[0].0, &loaded[0].1),
        (&loaded[1].0, &loaded[1].1),
    ]);
    let subject = state.relation("public", "argument_subject").unwrap();
    assert!(subject.triggers["accepted"].definition.contains("('-42')"));
    assert!(!subject.triggers.contains_key("rejected"));
    assert_eq!(
        loaded[1]
            .1
            .ddl_facts()
            .unanalyzable_statements
            .iter()
            .map(|statement| (statement.line, statement.valid_unsupported))
            .collect::<Vec<_>>(),
        [(1, false)]
    );
    assert!(state.relation("public", "after_invalid_trigger").is_some());
}

#[test]
fn replay_matches_qualified_builtin_routine_signatures() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-parser-review"),
        &["routine_signatures.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    assert!(
        state.opaque_statements.is_empty(),
        "{:?}",
        state.opaque_statements
    );
    let functions = state.functions.iter().collect::<Vec<_>>();
    let [(key, function)] = functions.as_slice() else {
        panic!(
            "expected one surviving function: {:?}",
            state.functions.keys()
        );
    };
    assert_eq!(key.name, "display_score");
    assert_eq!(key.argument_types, ["integer"]);
    assert!(function.body.as_deref().unwrap().contains("input + 1"));
}
