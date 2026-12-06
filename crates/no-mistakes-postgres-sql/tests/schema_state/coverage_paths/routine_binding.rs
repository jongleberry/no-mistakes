use super::{fixture_dir, load_sql_files, SchemaState};

#[path = "oid_dependencies.rs"]
mod oid_dependencies;

#[test]
fn sql_standard_routine_body_casts_record_catalog_dependencies() {
    let state = replay("routine_body_object_casts.sql");
    assert_eq!(
        state
            .functions
            .keys()
            .map(|key| key.name.as_str())
            .collect::<Vec<_>>(),
        ["cast_enum_string", "cast_regclass_string"]
    );
}

#[test]
fn uncertain_routine_shadows_and_replacements_do_not_supply_exact_bindings() {
    let state = replay("routine_uncertain_bindings.sql");
    let relation = state.relation("public", "writes").unwrap();
    assert!(!relation.coverage.triggers.is_proven());
    for name in ["maybe_replaced_caller", "replaced_transitive"] {
        assert!(
            state
                .functions
                .iter()
                .any(|(key, function)| { key.name == name && !function.has_proven_identity() }),
            "{name}"
        );
    }
    assert!(state.functions.iter().any(|(key, function)| {
        key.schema == "later_routine" && key.name == "on_write" && function.has_proven_identity()
    }));
}

fn replay(fixture: &str) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &[fixture]);
    SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)])
}
