use super::{fixture_dir, load_sql_files, SchemaState};

#[test]
fn conditional_routine_changes_withhold_only_the_selected_definitions() {
    let state = replay_fixture();
    for name in ["maybe_removed", "maybe_replaced"] {
        assert!(!routine_is_proven(&state, "public", name, &[]));
        assert!(routine_is_proven(&state, "potential_cascade", name, &[]));
    }
}

#[test]
fn conditional_replacement_keeps_creation_namespace_and_type_lookup_separate() {
    let sql = load_sql_files(
        &fixture_dir("edge-cases"),
        &["conditional_routine_type_path.sql"],
    );
    let state = SchemaState::from_named_files(&[(&sql[0].0, &sql[0].1)]);
    assert!(!routine_is_proven(
        &state,
        "priority",
        "label",
        &["migrator.status"]
    ));
    assert!(!routine_is_proven(
        &state,
        "priority",
        "label",
        &["public.status"]
    ));
    assert!(routine_is_proven(&state, "priority", "label", &["integer"]));
    assert!(routine_is_proven(
        &state,
        "priority",
        "scoped_label",
        &["archive.status"]
    ));
    assert!(!routine_is_proven(
        &state,
        "priority",
        "scoped_label",
        &["public.status"]
    ));
}

#[test]
fn skipped_cascades_withhold_transitive_routines_and_views() {
    let state = replay_fixture();
    for name in [
        "skipped_drop",
        "calls_skipped",
        "calls_transitively",
        "calls_typed",
    ] {
        assert!(!routine_is_proven(&state, "public", name, &[]), "{name}");
    }
    assert!(!routine_is_proven(
        &state,
        "potential_cascade",
        "skipped_drop",
        &[]
    ));
    assert!(routine_is_proven(
        &state,
        "public",
        "skipped_drop",
        &["integer"]
    ));
    for name in ["from_dropped_type", "from_other_type"] {
        assert!(
            state.functions.iter().any(|(key, function)| {
                key.schema == "public" && key.name == name && !function.has_proven_identity()
            }),
            "{name}"
        );
    }
    for name in ["via_routine", "via_view", "other_schema_view", "view_typed"] {
        assert!(!view_is_proven(&state, name), "{name}");
    }
    assert!(view_is_proven(&state, "other_overload_view"));
}

fn replay_fixture() -> SchemaState {
    let sql = load_sql_files(
        &fixture_dir("edge-cases"),
        &["review_uncertain_auxiliary_cascades.sql"],
    );
    SchemaState::from_named_files(&[(&sql[0].0, &sql[0].1)])
}

fn routine_is_proven(state: &SchemaState, schema: &str, name: &str, types: &[&str]) -> bool {
    state
        .functions
        .iter()
        .find(|(key, _)| key.schema == schema && key.name == name && key.argument_types == types)
        .unwrap()
        .1
        .has_proven_identity()
}

fn view_is_proven(state: &SchemaState, name: &str) -> bool {
    state
        .relation("public", name)
        .unwrap()
        .view
        .as_ref()
        .unwrap()
        .has_proven_definition()
}
