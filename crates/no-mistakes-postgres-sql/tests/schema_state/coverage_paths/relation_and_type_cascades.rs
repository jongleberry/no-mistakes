#[test]
fn dropping_partitioned_unique_index_cascades_leaf_foreign_keys() {
    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &["drop_attached_unique_index.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let leaf = state.relation("public", "drop_index_leaf").unwrap();
    assert!(leaf.indexes.is_empty());
    let reference = state.relation("public", "drop_index_refs_leaf").unwrap();
    assert!(reference.coverage.constraints.is_proven());
    assert!(reference.foreign_keys.is_empty());
    let unrelated = state
        .relation("public", "drop_index_refs_unrelated")
        .unwrap();
    assert!(unrelated.coverage.constraints.is_proven());
    assert_eq!(unrelated.foreign_keys.len(), 1);
}

#[test]
fn unknown_type_search_path_withholds_values_and_column_bindings() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["review_enum_scope.sql"]);
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    assert!(!state.enums[&("enum_review".into(), "status".into())].has_proven_values());
    assert!(state.enums[&("public".into(), "unchanged_status".into())].has_proven_values());
    let typed = state.relation("public", "typed_values").unwrap();
    assert!(!typed.coverage.columns.is_proven());
    assert!(typed.columns.iter().any(|col| col.name == "value"));
    assert!(typed.columns.iter().all(|col| col.name != "extra"));
    assert!(state.relation("public", "unknown_type_table").is_none());
    assert!(state
        .relation("public", "qualified_type_table")
        .unwrap()
        .coverage
        .columns
        .is_proven());
    let native = state.relation("public", "native_values").unwrap();
    assert_eq!(native.columns.len(), 2);
    assert_eq!(native.columns[0].name, "ordinary");
    assert_eq!(native.columns[1].name, "log_position");
    assert!(native
        .columns
        .iter()
        .all(|column| column.enum_type.is_none()));
}

#[test]
fn conditional_enum_changes_withhold_only_the_selected_values() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["review_conditional_enum.sql"]);
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    assert!(!state.enums[&("public".into(), "status".into())].has_proven_values());
    assert!(!state.enums[&("public".into(), "maybe_dropped_status".into())].has_proven_values());
    assert!(state.enums[&("enum_review".into(), "status".into())].has_proven_values());
}

#[test]
fn skipped_view_cascades_withhold_dependent_policy_proof() {
    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &["review_skipped_view_policies.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let restricted = state.relation("public", "restricted_rows").unwrap();
    let unrelated = state.relation("public", "unrelated_rows").unwrap();
    assert!(!restricted.coverage.rls.is_proven());
    assert!(unrelated.coverage.rls.is_proven());
}

#[test]
fn untracked_cascades_cannot_certify_dependent_keys_and_checks() {
    let directory = fixture_dir("edge-cases");
    let loaded = load_sql_files(
        &directory,
        &["review_external_type.sql", "review_unresolved_function.sql"],
    );
    let typed = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let unknown_key = typed.relation("public", "external_type_key").unwrap();
    assert!(!unknown_key.coverage.indexes.is_proven());
    assert!(!unknown_key.coverage.constraints.is_proven());
    assert!(typed
        .relation("public", "unaffected_type_key")
        .unwrap()
        .coverage
        .all_proven());
    let routine = SchemaState::from_named_files(&[(&loaded[1].0, &loaded[1].1)]);
    let target = routine
        .relation("public", "external_function_target")
        .unwrap();
    assert!(!target.coverage.constraints.is_proven());
    assert!(!target.coverage.indexes.is_proven());
}
