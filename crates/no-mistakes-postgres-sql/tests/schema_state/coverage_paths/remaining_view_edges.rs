use super::{fixture_dir, load_sql_files, SchemaState};
use no_mistakes_postgres_sql::SchemaView;

#[test]
fn partial_relation_bindings_and_repeated_distinct_labels_withhold_view_definitions() {
    let state = replay("review_view_expression_boundaries.sql");
    for name in [
        "known_and_untracked_sources",
        "wildcard_untracked_source",
        "distinct_duplicate_name",
    ] {
        assert!(!view(&state, name).has_proven_definition(), "{name}");
    }
    assert!(view(&state, "distinct_input").has_proven_definition());
    assert_eq!(view(&state, "values_queries").definition, "VALUES (1), (2)");
}

#[test]
fn relation_rename_preserves_regclass_and_inherited_trigger_bindings() {
    let state = replay("review_cascade_coverage_edges.sql");
    assert!(state
        .relation("public", "regclass_target_follower")
        .is_none());
    let child = state.relation("public", "trigger_rename_child").unwrap();
    assert_eq!(
        child.triggers["propagate_rename"].inherited_from,
        Some(("public".into(), "trigger_parent_after_rename".into())),
    );
}

#[test]
fn dropping_a_view_removes_a_constraint_trigger_that_references_it() {
    let fixtures = load_sql_files(
        &fixture_dir("edge-cases"),
        &[
            "review_cascade_coverage_edges.sql",
            "review_drop_view_constraint_trigger.sql",
        ],
    );
    let initial = SchemaState::from_named_files(&[(&fixtures[0].0, &fixtures[0].1)]);
    let constraint_trigger_base = initial
        .relation("public", "constraint_trigger_base")
        .unwrap();
    assert_eq!(
        constraint_trigger_base.triggers["observe_view"].referenced_table,
        Some(("public".into(), "constraint_trigger_reference".into())),
    );
    let dropped = SchemaState::from_named_files(&[
        (&fixtures[0].0, &fixtures[0].1),
        (&fixtures[1].0, &fixtures[1].1),
    ]);
    let constraint_trigger_base = dropped
        .relation("public", "constraint_trigger_base")
        .unwrap();
    assert!(!constraint_trigger_base
        .triggers
        .contains_key("observe_view"));
}

#[test]
fn unknown_routine_paths_withhold_same_name_candidates_and_dependents() {
    let state = replay("review_uncertain_auxiliary_branches.sql");
    for name in [
        "alternative_one",
        "alternative_two",
        "shared_destination",
        "possible_call",
        "depends_on_bare_view",
        "calls_qualified_external",
    ] {
        assert!(
            state
                .functions
                .iter()
                .any(|(key, function)| { key.name == name && !function.has_proven_identity() }),
            "{name}"
        );
    }
    for schema in ["public", "coverage_shadow"] {
        assert!(
            state.functions.iter().any(|(key, function)| {
                key.schema == schema
                    && key.name == "replace_by_path"
                    && !function.has_proven_identity()
            }),
            "{schema}"
        );
    }
    assert!(state.functions.iter().any(|(key, function)| {
        key.name == "unrelated_proven_function" && function.has_proven_identity()
    }));
    assert!(state.enums[&("public".into(), "same_label".into())].has_proven_values());
}

fn replay(fixture: &str) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &[fixture]);
    SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)])
}

fn view<'a>(state: &'a SchemaState, name: &str) -> &'a SchemaView {
    state
        .relation("public", name)
        .unwrap_or_else(|| panic!("missing {name}"))
        .view
        .as_ref()
        .unwrap()
}
