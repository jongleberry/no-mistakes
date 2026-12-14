use super::replay_review_fixture;

#[test]
fn postgres_replay_preserves_possible_edges_across_rename_and_native_create() {
    let state = replay_review_fixture("review-partition-lifecycle.sql");
    let parents: std::collections::BTreeSet<_> = state
        .possible_inheritance_parents()
        .map(|(schema, table)| (schema.as_str(), table.as_str()))
        .collect();
    for expected in [
        ("fallback", "renamed_parent"),
        ("public", "inheritance_root"),
        ("deployed", "rename_root"),
    ] {
        assert!(parents.contains(&expected), "{expected:?}");
    }
}

#[test]
fn postgres_replay_keeps_alternate_conditional_attachment_parents() {
    let state = replay_review_fixture("review-partition-lifecycle.sql");
    let child = state.relation("public", "regional_events").unwrap();
    assert_eq!(
        child.partition_of,
        Some(("public".to_owned(), "east_events".to_owned()))
    );
    assert!(child
        .possible_replacement_parents()
        .any(|parent| parent == &("public".to_owned(), "west_events".to_owned())));
}

#[test]
fn postgres_replay_invalidates_feasible_drop_and_attachment_dependents() {
    let state = replay_review_fixture("review-partition-lifecycle.sql");
    let fallback = state.relation("fallback", "drop_leaf").unwrap();
    assert!(!fallback.coverage.columns.is_proven());
    for (name, survives) in [("dependent_view", false), ("independent_view", true)] {
        let view = state
            .relation("public", name)
            .unwrap()
            .view
            .as_ref()
            .unwrap();
        assert_eq!(view.has_proven_presence(), survives, "{name}");
    }
    for name in ["attach_child", "attach_leaf"] {
        let coverage = &state.relation("deployed", name).unwrap().coverage;
        assert!(!coverage.indexes.is_proven(), "{name}");
        assert!(!coverage.constraints.is_proven(), "{name}");
        assert!(!coverage.columns.is_proven(), "{name}");
    }
}

#[test]
fn postgres_replay_scopes_incoming_foreign_keys_for_possible_alter_targets() {
    let state = replay_review_fixture("review-partition-lifecycle.sql");
    let readers = state.relation("public", "unrelated_reader").unwrap();
    assert!(readers.coverage.constraints.is_proven());
    assert!(state.opaque_statements.iter().any(|gap| {
        gap.line == 56
            && gap
                .target
                .as_ref()
                .is_some_and(|(schema, table)| schema == "public" && table == "conditional_item")
    }));
    assert!(state
        .opaque_statements
        .iter()
        .all(|gap| gap.target.is_some()));
}

#[test]
fn postgres_replay_keeps_the_fallback_for_unresolved_alter_dependencies() {
    use no_mistakes_postgres_sql::SchemaCoverageCategory;
    let state = replay_review_fixture("review-conditional-alter-fallback.sql");
    assert!(state.opaque_statements.iter().any(|gap| {
        gap.target.is_none()
            && gap
                .categories
                .contains(&SchemaCoverageCategory::Constraints)
    }));
    assert!(!state
        .relation("public", "readers")
        .unwrap()
        .coverage
        .constraints
        .is_proven());
}

#[test]
fn postgres_replay_withholds_foreign_keys_that_reference_feasible_cascade_partitions() {
    let state = replay_review_fixture("review-partition-lifecycle.sql");
    let reader = state.relation("public", "cascade_reader").unwrap();
    assert!(!reader.coverage.constraints.is_proven());
    assert!(state
        .relation("public", "unrelated_reader")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn postgres_replay_does_not_treat_an_attachment_as_creating_its_child() {
    let state = replay_review_fixture("review-partition-lifecycle.sql");
    let events = state.relation("public", "shadow_events").unwrap();
    assert!(events.columns.iter().any(|column| column.name == "payload"));
    assert!(events.coverage.columns.is_proven());
}

#[test]
fn postgres_replay_does_not_invalidate_leaf_references_when_only_the_parent_is_renamed() {
    let state = replay_review_fixture("review-partition-lifecycle.sql");
    let parent = state.relation("public", "parent_receipts").unwrap();
    assert!(!parent.coverage.constraints.is_proven());
    let leaf = state.relation("public", "leaf_receipts").unwrap();
    assert!(leaf.coverage.constraints.is_proven());
}

#[test]
fn postgres_replay_retains_possible_untracked_attachment_targets() {
    let state = replay_review_fixture("review-partition-lifecycle.sql");
    let events = state.relation("public", "external_shadow_events").unwrap();
    assert!(events.unique_constraints.is_empty());
    assert!(!events.coverage.constraints.is_proven());
}

#[test]
fn postgres_replay_accounts_for_dependencies_behind_uncertain_search_path_bindings() {
    let state = replay_review_fixture("review-dependent-fallbacks.sql");
    let fallback = state.relation("archive", "dropped_child").unwrap();
    assert!(!fallback.coverage.columns.is_proven());
    let view = state
        .relation("archive", "view_name")
        .unwrap()
        .view
        .as_ref()
        .unwrap();
    assert!(!view.has_proven_presence());
    let keep_view = state
        .relation("public", "keep_view")
        .unwrap()
        .view
        .as_ref()
        .unwrap();
    assert!(keep_view.has_proven_presence());
    let consumer = state.relation("public", "leaf_consumer").unwrap();
    assert!(!consumer.coverage.constraints.is_proven());
    assert!(state
        .relation("public", "keep_table")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn postgres_replay_preserves_definite_drop_results_and_uncertain_dependents() {
    let state = replay_review_fixture("review-dependent-fallbacks.sql");
    let view = state
        .relation("public", "partition_projection")
        .unwrap()
        .view
        .as_ref()
        .unwrap();
    assert!(!view.has_proven_presence());
    let referencing = state.relation("public", "partition_reference").unwrap();
    assert!(!referencing.coverage.constraints.is_proven());
    let recreated = state.relation("app", "view_name").unwrap();
    assert!(recreated.primary_key.is_some());
}

#[test]
fn postgres_replay_keeps_shadowing_destinations_of_conditional_view_renames() {
    let state = replay_review_fixture("review-dependent-fallbacks.sql");
    let binding = state.relation("app", "renamed_view").unwrap();
    assert!(binding.primary_key.is_none());
    assert!(!binding.view.as_ref().unwrap().has_proven_presence());
}

#[test]
fn postgres_replay_preserves_conditional_view_schema_moves_and_uncertain_view_cascades() {
    let state = replay_review_fixture("review-dependent-fallbacks.sql");
    let moved = state.relation("app", "moved_view").unwrap();
    assert!(moved.primary_key.is_none());
    assert!(!moved.view.as_ref().unwrap().has_proven_presence());
    assert!(state.relation("app", "cascade_view").is_none());
    let fallback = state
        .relation("public", "fallback_projection")
        .unwrap()
        .view
        .as_ref()
        .unwrap();
    assert!(!fallback.has_proven_presence());
}

#[test]
fn postgres_replay_keeps_index_collisions_and_chained_view_destinations_uncertain() {
    let state = replay_review_fixture("review-dependent-fallbacks.sql");
    let target = state.relation("public", "events_index_target").unwrap();
    assert!(target.indexes.is_empty());
    assert!(!target.coverage.indexes.is_proven());
    assert!(state.relation("public", "chained_events").is_none());
    assert!(state.opaque_statements.iter().any(|gap| gap
        .target
        .as_ref()
        .is_some_and(|(schema, name)| schema == "public" && name == "chained_events")));
}

#[test]
fn postgres_replay_considers_all_view_move_sources_and_keeps_occupied_destinations() {
    let state = replay_review_fixture("review-dependent-fallbacks.sql");
    let occupied = state.relation("public", "blocked_summary").unwrap();
    assert!(occupied.coverage.all_proven());
    let fallback = state.relation("public", "fallback_index_target").unwrap();
    assert!(fallback.indexes.is_empty());
    assert!(!fallback.coverage.indexes.is_proven());
}

#[test]
fn postgres_replay_routes_shadowed_view_moves_to_the_namespace_replay() {
    let state = replay_review_fixture("review-dependent-fallbacks.sql");
    let fallback = state.relation("public", "known_fallback_target").unwrap();
    assert!(fallback.indexes.is_empty());
    assert!(!fallback.coverage.indexes.is_proven());
}

#[test]
fn postgres_replay_moves_possible_materialized_views_past_retained_plain_views() {
    let state = replay_review_fixture("review-view-kind-shadow.sql");
    let events = state.relation("public", "events").unwrap();
    assert!(events.indexes.is_empty());
    assert!(!events.coverage.indexes.is_proven());
    assert!(state.relation("public", "unrelated").unwrap().indexes["unrelated_idx"].proven);
}

#[test]
fn postgres_replay_conditional_temp_discards_can_redirect_conditional_drops() {
    let state = replay_review_fixture("review-conditional-temp-drop.sql");
    let items = state.relation("public", "items").unwrap();
    assert!(!items.coverage.constraints.is_proven());
}

#[test]
fn postgres_replay_uses_the_restored_creation_namespace_for_conditional_tables() {
    let state = replay_review_fixture("review-savepoint-create.sql");
    assert!(state
        .possible_inheritance_parents()
        .any(|(schema, name)| schema == "public" && name == "parent"));
}

#[test]
fn postgres_replay_temp_shadows_leave_off_path_inheritance_keys_alone() {
    let state = replay_review_fixture("review-replacement-bindings.sql");
    let parents: std::collections::BTreeSet<_> = state
        .possible_inheritance_parents()
        .map(|(schema, name)| (schema.as_str(), name.as_str()))
        .collect();
    assert!(parents.contains(&("public", "shadow_parent")));
    assert!(!parents.contains(&("archive", "shadow_parent")));
}

#[test]
fn postgres_replay_renames_a_single_feasible_replacement() {
    let state = replay_review_fixture("review-replacement-bindings.sql");
    assert!(state
        .relation("public", "archived_events")
        .unwrap()
        .may_be_absent());
    let fresh = state.relation("public", "rename_events").unwrap();
    assert!(fresh.primary_key.is_some());
}

#[test]
fn postgres_replay_cascades_reattached_inheritance_replacements() {
    let state = replay_review_fixture("review-replacement-bindings.sql");
    let fresh = state.relation("public", "attach_events").unwrap();
    assert!(fresh.primary_key.is_some());
}
