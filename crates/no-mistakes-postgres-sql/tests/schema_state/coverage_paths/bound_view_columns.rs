use super::{fixture_dir, load_sql_files, SchemaState};
use no_mistakes_postgres_sql::CategoryCoverage;

#[test]
fn grouping_names_bind_to_creation_time_inputs_before_output_aliases() {
    let state = replay("review_bound_view_columns.sql");
    assert!(view_is_proven(&state, "group_alias_output"));
    assert!(state.relation("public", "group_shadow_output").is_none());
    assert!(!view_is_proven(&state, "group_set_output"));
    assert!(state.relation("public", "group_set_output").is_some());
    assert!(view_is_proven(&state, "distinct_key_output"));
}

#[test]
fn table_row_types_follow_relation_rename_and_cascade() {
    let state = replay("review_bound_view_columns.sql");
    assert!(state.relation("public", "cast_row_output").is_none());
    assert!(state.relation("public", "cast_bare_row_output").is_none());
    assert!(view_is_proven(&state, "cast_integer_output"));
    assert!(view_is_proven(&state, "cast_enum_output"));
}

#[test]
fn absent_row_type_bindings_withhold_only_matching_views_after_cascade() {
    let state = replay("review_external_row_types.sql");
    assert!(!view_is_proven(&state, "external_row_view"));
    assert!(!view_is_proven(&state, "later_known_row_view"));
    assert!(!view_is_proven(&state, "later_known_bare_row_view"));
    assert!(view_is_proven(&state, "external_builtin_view"));
}

#[test]
fn column_cascades_withhold_expanded_row_constructor_views() {
    let state = replay("review_row_constructor_columns.sql");
    assert!(!view_is_proven(&state, "expanded_constructor"));
    assert!(!view_is_proven(&state, "expanded_tuple"));
    assert!(view_is_proven(&state, "independent_tuple"));
    assert!(view_is_proven(&state, "whole_row_function"));
}

#[test]
fn conditional_view_replacement_and_drop_withhold_dependent_definitions() {
    let state = replay("review_conditional_view_mutations.sql");
    for name in ["maybe_replaced", "maybe_dropped", "maybe_dropped_child"] {
        assert!(!view_is_proven(&state, name), "{name}");
    }
    assert!(view_is_proven(&state, "retained_view"));
    let dropped = state.relation("public", "maybe_dropped").unwrap();
    assert!(
        matches!(
            &dropped.coverage.columns,
            CategoryCoverage::Unknown { file, line: 10, .. }
                if file == "review_conditional_view_mutations.sql"
        ),
        "{:?}",
        dropped.coverage.columns
    );
}

#[test]
fn a_relation_cascade_withholds_policies_with_stored_relation_oids() {
    let state = replay("review_policy_relation_oid.sql");
    let matching = state.relation("public", "oid_policy_survivor").unwrap();
    assert!(!matching.coverage.rls.is_proven());
    let control = state.relation("public", "oid_policy_control").unwrap();
    assert!(control.coverage.rls.is_proven());
    assert!(control.policies.contains_key("different_oid"));
}

#[test]
fn implicit_regclass_literals_bind_to_views_through_catalog_functions() {
    let state = replay("review_view_implicit_regclass.sql");
    for name in ["view_relation_size", "view_table_size"] {
        assert!(state.relation("public", name).is_none(), "{name}");
    }
    assert!(view_is_proven(&state, "view_plain_text"));
    assert!(view_is_proven(&state, "non_catalog_view_size"));
    assert!(view_is_proven(&state, "runtime_oid_size"));
}

#[test]
fn update_target_is_bound_even_when_a_cte_has_the_same_name() {
    let state = replay("01_review_cte_update_target.sql");
    assert!(
        state.opaque_statements.is_empty(),
        "{:#?}",
        state.opaque_statements
    );
    let (key, routine) = state.functions.iter().next().expect("function survives");
    assert_eq!(key.name, "update_with_cte");
    assert!(routine.has_proven_identity());
    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &[
            "01_review_cte_update_target.sql",
            "02_review_cte_update_drop_target.sql",
        ],
    );
    let dropped = SchemaState::from_named_files(&[
        (&loaded[0].0, &loaded[0].1),
        (&loaded[1].0, &loaded[1].1),
    ]);
    assert!(!dropped.functions[key].has_proven_identity());
}

fn replay(file: &str) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &[file]);
    SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)])
}

fn view_is_proven(state: &SchemaState, name: &str) -> bool {
    state
        .relation("public", name)
        .expect("view survives")
        .view
        .as_ref()
        .unwrap()
        .has_proven_definition()
}
