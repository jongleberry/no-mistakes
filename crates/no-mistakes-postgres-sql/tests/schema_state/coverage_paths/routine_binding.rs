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
    assert!(!relation.triggers.contains_key("on_write"));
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

#[test]
fn ambiguous_function_cascades_withhold_tracked_and_external_view_chains() {
    let state = replay("routine_candidate_views.sql");
    for name in [
        "tracked_call",
        "tracked_call_child",
        "external_call",
        "external_call_child",
    ] {
        let view = state
            .relation("public", name)
            .unwrap()
            .view
            .as_ref()
            .unwrap();
        assert!(!view.has_proven_definition(), "{name}");
    }
    assert!(state
        .relation("public", "independent_call")
        .unwrap()
        .view
        .as_ref()
        .unwrap()
        .has_proven_definition());
}

#[test]
fn untracked_routine_cascades_invalidate_view_chains_after_opaque_ddl() {
    let state = replay("routine_candidate_views_opaque.sql");
    assert!(state.opaque_statements.iter().any(|item| item.line == 3
        && item
            .categories
            .contains(&no_mistakes_postgres_sql::SchemaCoverageCategory::Indexes)));
    for name in ["external_after_opaque", "child_after_opaque"] {
        let view = state
            .relation("public", name)
            .unwrap()
            .view
            .as_ref()
            .unwrap();
        assert!(!view.has_proven_definition(), "{name}");
    }
}

fn replay(fixture: &str) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &[fixture]);
    SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)])
}
