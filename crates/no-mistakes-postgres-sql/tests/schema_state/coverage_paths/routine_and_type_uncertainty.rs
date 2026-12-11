#[test]
fn a_proven_view_call_signature_does_not_bind_to_a_different_overload() {
    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &["view_function_cast_overloads.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let schema = "view_overload";
    assert!(state.relation(schema, "typed_tracked").is_none());
    let external = state.relation(schema, "typed_external").unwrap();
    assert!(!external.view.as_ref().unwrap().has_proven_definition());
    assert!(!external.coverage.indexes.is_proven());
}

#[test]
fn optional_untracked_routine_drop_withholds_matching_column_defaults_only() {
    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &["review_optional_routine_cascades.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let invoices = state.relation("forgotten", "invoices").unwrap();
    assert!(!invoices.coverage.columns.is_proven());
    assert!(invoices.coverage.constraints.is_proven());
    assert!(state
        .relation("forgotten", "retained")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn routine_defaults_bind_exact_calls_and_body_candidates_propagate_uncertainty() {
    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &["review_routine_default_arguments.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    assert!(
        state.opaque_statements.is_empty(),
        "{:?}",
        state.opaque_statements
    );
    assert_eq!(
        state
            .functions
            .iter()
            .map(|(key, function)| (&*key.name, function.has_proven_identity()))
            .collect::<Vec<_>>(),
        [("second_caller", false), ("unqualified", false)]
    );
    assert!(!state
        .relation("arguments", "users")
        .unwrap()
        .coverage
        .columns
        .is_proven());
    assert!(state
        .relation("arguments", "retained")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn optional_untracked_type_drop_withholds_scalar_and_array_cast_constraints() {
    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &["review_external_type_casts.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let ledger = state.relation("external_types", "ledger").unwrap();
    assert!(!ledger.coverage.constraints.is_proven());
    assert!(ledger.coverage.columns.is_proven());
    assert_eq!(ledger.check_constraints.len(), 2);
    assert!(state
        .relation("external_types", "retained")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn enum_label_renames_preserve_order_and_track_path_uncertainty() {
    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &["review_enum_label_rename.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    assert!(state.has_relation_opacity());
    assert!(!state.has_relation_audit_opacity());
    let enum_type = |schema: &str, name: &str| &state.enums[&(schema.into(), name.into())];
    let public_status = enum_type("public", "Status");
    assert!(public_status.has_proven_values());
    assert_eq!(public_status.values, ["first", "In progress", "complete"]);
    let internal_status = enum_type("enum_labels", "Status");
    assert!(internal_status.has_proven_values());
    assert_eq!(internal_status.values, ["Internal", "done"]);
    let public_conditional = enum_type("public", "conditional_labels");
    assert!(public_conditional.has_proven_values());
    assert_eq!(public_conditional.values, ["pending"]);
    assert!(!enum_type("enum_labels", "conditional_labels").has_proven_values());
    assert!(!enum_type("public", "unresolved_labels").has_proven_values());
    assert!(!enum_type("enum_labels", "unresolved_labels").has_proven_values());
}
