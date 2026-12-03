use super::{fixture_dir, load_sql_files};
use no_mistakes_postgres_sql::SchemaState;

#[test]
fn view_renames_change_identities_and_retain_dependents_and_indexes() {
    let loaded = load_sql_files(&fixture_dir("ddl-view-bindings"), &["6_view_renames.sql"]);
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    for name in ["active_items", "materialized_items", "never_created"] {
        assert!(state.relation("public", name).is_none());
    }
    assert_eq!(
        state
            .relation("public", "current_items")
            .unwrap()
            .comment
            .as_deref(),
        Some("original")
    );
    let materialized = state
        .relation("public", "current_materialized_items")
        .unwrap();
    assert!(materialized.indexes["materialized_items_key"]
        .definition
        .contains("current_materialized_items"));
    let child = state
        .relation("public", "active_items_descendant")
        .unwrap()
        .view
        .as_ref()
        .unwrap();
    assert!(child
        .dependencies
        .contains(&("public".into(), "current_items".into())));
    assert!(!child.has_proven_definition());
    assert!(state.opaque_statements.is_empty());
}

#[test]
fn uncertain_view_renames_withhold_the_old_definitions() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-view-bindings"),
        &["7_uncertain_view_renames.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    for name in ["conditional_view", "unknown_view", "unrelated_view"] {
        let view = state
            .relation("public", name)
            .unwrap()
            .view
            .as_ref()
            .unwrap();
        assert_eq!(view.has_proven_definition(), name == "unrelated_view");
    }
}
