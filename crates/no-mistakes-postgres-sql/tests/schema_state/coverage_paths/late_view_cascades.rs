use super::{fixture_dir, load_sql_files, SchemaState};
use no_mistakes_postgres_sql::SchemaView;

#[test]
fn uncertain_cascades_withhold_views_and_allow_fresh_creation() {
    let state = replay("review_late_view_cascade_uncertainty.sql");
    let recreated = state.relation("public", "recreatable_join").unwrap();
    assert_eq!(recreated.comment, None);
    let recreated = recreated.view.as_ref().unwrap();
    assert!(recreated.has_proven_definition());
    assert_eq!(recreated.definition, "SELECT 42 AS value");
    for name in [
        "recreatable_join_child",
        "incomplete_replacement",
        "incomplete_replacement_child",
        "signature_view",
    ] {
        assert!(!view(&state, name).has_proven_definition(), "{name}");
    }
    assert!(!routine_is_proven(&state, "depends_on_view_signature"));
    assert!(routine_is_proven(&state, "independent_of_view_signature"));
}

#[test]
fn distinct_output_aliases_and_catalog_casts_do_not_bind_namesakes() {
    let state = replay("review_late_distinct_and_casts.sql");
    for name in [
        "distinct_alias_view",
        "implicit_builtin_range",
        "plain_relation_text",
    ] {
        assert!(view(&state, name).has_proven_definition(), "{name}");
    }
    for name in [
        "explicit_shadow_range",
        "path_shadow_range",
        "explicit_regclass_reference",
    ] {
        assert!(state.relation("public", name).is_none(), "{name}");
    }
}

#[test]
fn untracked_type_cascades_withhold_routine_signatures_and_their_views() {
    let state = replay("review_late_type_cascade.sql");
    for name in ["external_signature", "external_result"] {
        assert!(!routine_is_proven(&state, name), "{name}");
    }
    assert!(routine_is_proven(&state, "independent_of_external_type"));
    assert!(!view(&state, "external_type_function_view").has_proven_definition());
}

fn view<'a>(state: &'a SchemaState, name: &str) -> &'a SchemaView {
    state
        .relation("public", name)
        .unwrap_or_else(|| panic!("missing {name}"))
        .view
        .as_ref()
        .unwrap()
}

fn routine_is_proven(state: &SchemaState, name: &str) -> bool {
    state
        .functions
        .iter()
        .find(|(key, _)| key.name == name)
        .unwrap()
        .1
        .has_proven_identity()
}

fn replay(fixture: &str) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &[fixture]);
    SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)])
}
