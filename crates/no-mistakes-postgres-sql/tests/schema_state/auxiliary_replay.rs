use super::*;

#[test]
fn unknown_search_path_only_blocks_ddl_with_unqualified_dependencies() {
    let migrations = load_sql_files(
        &fixture_dir("ddl-search-path"),
        &["unknown_search_path.sql"],
    );
    let state = SchemaState::from_named_files(&[(&migrations[0].0, &migrations[0].1)]);
    for name in [
        "known_view",
        "known_copy",
        "known_inherited",
        "known_partition",
        "known_fk",
        "after_reset",
    ] {
        assert!(state.relation("path_case", name).is_some(), "{name}");
    }
    for name in [
        "dropped_view",
        "unknown_view",
        "unknown_expression_view",
        "unknown_copy",
        "unknown_inherited",
        "unknown_partition",
        "unknown_fk",
    ] {
        assert!(state.relation("path_case", name).is_none(), "{name}");
    }
    let subject = state.relation("path_case", "subject").unwrap();
    assert_eq!(
        subject
            .columns
            .iter()
            .map(|col| col.name.as_str())
            .collect::<Vec<_>>(),
        ["id", "known_fk"]
    );
    assert_eq!(subject.foreign_keys.len(), 2);
    assert!(subject.foreign_keys.contains_key("known_other_fk"));
    assert_eq!(
        subject
            .triggers
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["known_trigger"]
    );
    let enum_type = &state.enums[&("path_case".into(), "state".into())];
    assert_eq!(enum_type.values, ["pending", "done"]);
    assert_eq!(enum_type.comment.as_deref(), Some("Fully qualified"));
    assert_eq!(state.enums.len(), 1);
    assert_eq!(state.functions.len(), 2);
    assert!(state
        .relation("path_case", "after_reset")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn comments_follow_object_lookup_and_row_trigger_drops_reach_partitions() {
    let migrations = load_sql_files(&fixture_dir("ddl-search-path"), &["auxiliary_replay.sql"]);
    let state = SchemaState::from_named_files(&[(&migrations[0].0, &migrations[0].1)]);
    assert!(
        state.opaque_statements.is_empty(),
        "{:?}",
        state.opaque_statements
    );
    let first = state.relation("first_state", "items").unwrap();
    let second = state.relation("second_state", "items").unwrap();
    assert_eq!(
        first.indexes["lookup_idx"].comment.as_deref(),
        Some("First index")
    );
    assert_eq!(
        second.indexes["lookup_idx"].comment.as_deref(),
        Some("Visible index")
    );
    assert_eq!(
        state.sequences[&("first_state".into(), "numbering".into())].comment,
        None
    );
    assert_eq!(
        state.sequences[&("second_state".into(), "numbering".into())]
            .comment
            .as_deref(),
        Some("Visible sequence")
    );
    assert_eq!(
        state.enums[&("first_state".into(), "category".into())]
            .comment
            .as_deref(),
        Some("Categories")
    );
    let comments: Vec<_> = state
        .functions
        .iter()
        .filter(|(key, _)| key.name == "score")
        .map(|(key, function)| (key.argument_types[0].as_str(), function.comment.as_deref()))
        .collect();
    assert_eq!(
        comments,
        [("integer", Some("Scores an integer")), ("text", None)]
    );
    let partition = state.relation("first_state", "items_child").unwrap();
    for relation in [first, partition] {
        assert_eq!(
            relation
                .triggers
                .keys()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            ["keep_row"]
        );
        assert!(relation.coverage.all_proven());
    }
}

#[test]
fn unresolved_relation_ddl_only_invalidates_affected_categories() {
    use SchemaCoverageCategory as Cat;
    let migrations = load_sql_files(
        &fixture_dir("ddl-search-path"),
        &["unresolved_relation.sql"],
    );
    let state = SchemaState::from_named_files(&[(&migrations[0].0, &migrations[0].1)]);
    let before = state.relation("public", "before_external_ddl").unwrap();
    assert!(!before.coverage.rls.is_proven());
    assert!(!before.coverage.triggers.is_proven());
    assert!(before.coverage.columns.is_proven());
    assert!(state
        .relation("public", "after_external_ddl")
        .unwrap()
        .coverage
        .all_proven());
    assert_eq!(
        state
            .opaque_statements
            .iter()
            .map(|statement| (
                statement.line,
                statement.target.as_ref(),
                statement.categories.as_slice()
            ))
            .collect::<Vec<_>>(),
        [(2, None, &[Cat::Rls][..]), (3, None, &[Cat::Triggers][..])]
    );
}

#[test]
fn variadic_calls_keep_candidate_dependents_and_exact_drop_if_exists_removes_uncertain_routine() {
    let migrations = load_sql_files(
        &fixture_dir("edge-cases"),
        &["routine_variadic_and_drop_if_exists.sql"],
    );
    let state = SchemaState::from_named_files(&[(&migrations[0].0, &migrations[0].1)]);
    let g = state
        .functions
        .iter()
        .find(|(key, _)| key.schema == "public" && key.name == "g")
        .map(|(_, function)| function)
        .expect("public.g() must stay present as uncertain instead of being dropped");
    assert!(!g.has_proven_identity());
    let kept = state
        .relation("public", "kept")
        .expect("public.kept survives");
    assert!(!kept.coverage.columns.is_proven());
    assert_eq!(
        kept.columns[0].default_expression.as_deref(),
        Some("public.g()")
    );
    assert!(
        !state
            .functions
            .keys()
            .any(|key| key.schema == "public" && key.name == "h"),
        "unconditional DROP FUNCTION IF EXISTS must remove uncertain public.h()"
    );
    assert!(
        !state
            .functions
            .keys()
            .any(|key| key.schema == "public" && key.name == "h_cascade"),
        "unconditional DROP FUNCTION IF EXISTS CASCADE must remove uncertain public.h_cascade()"
    );
    let calls_h_cascade = state
        .functions
        .iter()
        .find(|(key, _)| key.schema == "public" && key.name == "calls_h_cascade")
        .map(|(_, function)| function)
        .expect("public.calls_h_cascade() remains in state with uncertain identity");
    assert!(!calls_h_cascade.has_proven_identity());
}
