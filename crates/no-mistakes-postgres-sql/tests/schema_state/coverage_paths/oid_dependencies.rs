use super::{fixture_dir, load_sql_files, SchemaState};

fn replay(fixture: &str) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("ddl-oid-dependency"), &[fixture]);
    SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)])
}

#[test]
fn regtype_constants_in_atomic_routines_and_defaults_bind_the_named_type() {
    let state = replay("1_regtype.sql");
    assert!(
        state.opaque_statements.is_empty(),
        "{:?}",
        state.opaque_statements
    );
    assert_eq!(
        state
            .functions
            .keys()
            .map(|key| key.name.as_str())
            .collect::<Vec<_>>(),
        ["text_type_oid"]
    );
}

#[test]
fn regprocedure_and_chronology_distinguish_proven_drops_from_possible_dependencies() {
    let state = replay("3_regprocedure_and_chronology.sql");
    let table = |name| state.relation("public", name).unwrap();
    for name in ["late_called_default", "late_proc_default"] {
        assert!(table(name).coverage.columns.is_proven(), "{name}");
        assert!(
            table(name).columns[0].default_expression.is_none(),
            "{name}"
        );
    }
    for name in ["late_unrelated_proc", "late_plain_text"] {
        assert!(table(name).coverage.columns.is_proven(), "{name}");
        assert!(
            table(name).columns[0].default_expression.is_some(),
            "{name}"
        );
    }
    for name in ["late_chronology", "late_copied_chronology"] {
        assert!(!table(name).coverage.columns.is_proven(), "{name}");
        assert!(
            table(name).columns[0].default_expression.is_some(),
            "{name}"
        );
    }
}

#[test]
fn update_from_a_table_function_does_not_depend_on_the_same_named_table() {
    let state = replay("4_update_from_routine.sql");
    assert!(
        state.opaque_statements.is_empty(),
        "{:?}",
        state.opaque_statements
    );
    assert!(state.relation("public", "late_same_name").is_none());
    assert!(state
        .functions
        .iter()
        .any(|(key, function)| key.name == "late_update_from" && function.has_proven_identity()));
}

#[test]
fn regclass_defaults_withhold_proof_of_only_the_matching_relation_reference() {
    let state = replay("5_regclass_defaults.sql");
    let table = |name| state.relation("public", name).unwrap();
    for name in ["late_implicit_oid", "late_function_oid"] {
        assert!(!table(name).coverage.columns.is_proven(), "{name}");
    }
    for name in ["late_control_oid", "late_control_text"] {
        assert!(table(name).coverage.columns.is_proven(), "{name}");
        assert!(
            table(name).columns[0].default_expression.is_some(),
            "{name}"
        );
    }
}

#[test]
fn altered_policies_and_copied_generated_expressions_keep_creation_evidence() {
    let state = replay("6_stored_expression_chronology.sql");
    let secured = state.relation("public", "policy_history").unwrap();
    assert!(secured.coverage.rls.is_proven());
    assert!(!secured.policies.contains_key("edited"));
    assert!(secured.policies.contains_key("kept"));
    for name in ["generated_source", "generated_copy", "generated_child"] {
        let relation = state.relation("public", name).unwrap();
        assert!(relation.coverage.columns.is_proven(), "{name}");
        assert_eq!(relation.columns.len(), 1, "{name}");
        assert_eq!(relation.columns[0].name, "id", "{name}");
    }
}

#[test]
fn regclass_assignment_null_numeric_and_runtime_shapes_keep_distinct_proof() {
    let state = replay("7_relation_oid_shapes.sql");
    let table = |name| state.relation("public", name).unwrap();
    for name in ["qualified_implicit", "numeric_oid", "runtime_regclass"] {
        assert!(!table(name).coverage.columns.is_proven(), "{name}");
    }
    for name in [
        "null_implicit",
        "nested_regclass_control",
        "named_arg_control",
    ] {
        assert!(table(name).coverage.columns.is_proven(), "{name}");
    }
    assert!(table("nested_regclass").columns[0]
        .default_expression
        .is_some());
}

#[test]
fn scoped_regprocedure_candidates_withhold_ambiguous_defaults_without_removing_them() {
    let state = replay("9_regprocedure_candidates.sql");
    let table = |name| state.relation("public", name).unwrap();
    for name in ["typed_pointer", "numeric_pointer", "external_pointer"] {
        assert!(!table(name).coverage.columns.is_proven(), "{name}");
        assert!(
            table(name).columns[0].default_expression.is_some(),
            "{name}"
        );
    }
    for name in ["null_pointer", "known_survivor"] {
        assert!(table(name).coverage.columns.is_proven(), "{name}");
    }
    assert!(table("known_survivor").columns[0]
        .default_expression
        .is_some());
}

#[test]
fn zero_argument_routines_and_database_qualified_text_are_not_relation_references() {
    let state = replay("10_dropped_name_controls.sql");
    for name in ["zero_arg_control", "database_qualified_text"] {
        let table = state.relation("public", name).unwrap();
        assert!(table.coverage.columns.is_proven(), "{name}");
        assert!(table.columns[0].default_expression.is_some(), "{name}");
    }
}
