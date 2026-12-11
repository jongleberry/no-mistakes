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
