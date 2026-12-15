use super::replay_review_fixture;
use no_mistakes_postgres_sql::SchemaRelationKind;

#[test]
fn guarded_materialized_view_can_preserve_an_older_source() {
    let state = replay_review_fixture("follow-up-view-guarded-source.sql");
    let child = state.relation("public", "child_view").unwrap();
    assert!(!child.view.as_ref().unwrap().has_proven_presence());
    assert_eq!(
        state.omitted_relation_kind(&("public".into(), "child_view".into())),
        None
    );
}

#[test]
fn possible_cascade_excludes_views_created_after_the_dependent() {
    let state = replay_review_fixture("follow-up-view-late-source.sql");
    let child = state.relation("public", "child_view").unwrap();
    assert!(child.view.as_ref().unwrap().has_proven_presence());
    assert_eq!(
        state.omitted_relation_kind(&("public".into(), "child_view".into())),
        Some(SchemaRelationKind::View)
    );
}

#[test]
fn possible_view_cascade_matches_unresolved_creation_paths() {
    let state = replay_review_fixture("follow-up-view-cascade-candidates.sql");
    for name in ["child_view", "grandchild_view"] {
        let view = state
            .relation("public", name)
            .unwrap()
            .view
            .as_ref()
            .unwrap();
        assert!(!view.has_proven_presence(), "{name}");
        assert_eq!(
            state.omitted_relation_kind(&("public".into(), name.into())),
            None
        );
    }
    let independent = state
        .relation("archive", "independent_view")
        .unwrap()
        .view
        .as_ref()
        .unwrap();
    assert!(independent.has_proven_presence());
    assert_eq!(
        state.omitted_relation_kind(&("archive".into(), "independent_view".into())),
        Some(SchemaRelationKind::View)
    );
}

#[test]
fn view_binding_follow_up_cascade_requires_proven_root_removal() {
    let state = replay_review_fixture("follow-up-view-cascade-root.sql");
    for name in ["moved_child", "table_moved"] {
        assert!(state.relation("public", name).is_none(), "{name}");
        let binding = ("public".into(), name.into());
        assert!(state
            .opaque_statements
            .iter()
            .any(|gap| gap.target.as_ref() == Some(&binding)));
    }
    let replacement = state.relation("public", "confirmed_moved").unwrap();
    assert_eq!(replacement.kind, SchemaRelationKind::Table);
    assert!(replacement.coverage.all_proven());
}

#[test]
fn view_binding_follow_up_cascade_keeps_the_possible_table_definition() {
    let state = replay_review_fixture("follow-up-view-cascade-table.sql");
    let key = ("public".into(), "sample_view".into());
    assert_eq!(
        state.omitted_relation_kind(&key),
        Some(SchemaRelationKind::Table)
    );
    assert!(state.relation("public", "sample_view").is_none());
    assert!(state
        .opaque_statements
        .iter()
        .any(|gap| gap.target.as_ref() == Some(&key)));
}

#[test]
fn view_binding_follow_up_cascade_retires_a_renamed_view_with_its_source() {
    let state = replay_review_fixture("follow-up-view-rename-cascade.sql");
    let replacement = state.relation("public", "moved").unwrap();
    assert_eq!(replacement.kind, SchemaRelationKind::Table);
    assert!(replacement.coverage.all_proven());
    for name in ["moved_other", "moved_alternate"] {
        assert!(state.relation("public", name).is_none(), "{name}");
        let surviving = ("public".into(), name.into());
        assert!(state
            .opaque_statements
            .iter()
            .any(|gap| gap.target.as_ref() == Some(&surviving)));
    }
}

#[test]
fn view_binding_follow_up_rename_preserves_fallback_destinations() {
    let state = replay_review_fixture("follow-up-view-rename.sql");
    for schema in ["staging", "public"] {
        let binding = (schema.to_owned(), "moved".to_owned());
        assert_eq!(state.relation(schema, "moved").map(|rel| rel.kind), None);
        assert!(state
            .opaque_statements
            .iter()
            .any(|gap| gap.target.as_ref() == Some(&binding)));
    }
}

#[test]
fn view_binding_follow_up_cascade_retires_only_definitely_removed_view_gaps() {
    let state = replay_review_fixture("follow-up-view-cascade.sql");
    let replacement = state.relation("public", "sample_view").unwrap();
    assert_eq!(replacement.kind, SchemaRelationKind::Table);
    assert!(replacement.coverage.all_proven());
    assert!(!state.opaque_statements.iter().any(|gap| {
        gap.target
            .as_ref()
            .is_some_and(|(_, name)| name == "sample_view")
    }));
    for possible_survivor in ["uncertain_view", "recreated_view"] {
        assert!(state.opaque_statements.iter().any(|gap| {
            gap.target
                .as_ref()
                .is_some_and(|(_, name)| name == possible_survivor)
        }));
    }
}

#[test]
fn view_binding_follow_up_rename_retires_the_possible_source_kind() {
    let state = replay_review_fixture("follow-up-view-kind.sql");
    for (source, destination) in [
        ("sample_view", "archived_sample"),
        ("other_view", "archived_other"),
    ] {
        assert_eq!(
            state.omitted_relation_kind(&("public".into(), source.into())),
            Some(SchemaRelationKind::View)
        );
        assert_eq!(
            state.omitted_relation_kind(&("public".into(), destination.into())),
            Some(SchemaRelationKind::Table)
        );
    }
}

#[test]
fn view_binding_follow_up_bare_create_keeps_the_known_schema() {
    let state = replay_review_fixture("follow-up-view-create.sql");
    assert_eq!(
        state.omitted_relation_kind(&("public".into(), "sample_view".into())),
        Some(SchemaRelationKind::View)
    );
    assert!(state
        .relation("public", "samples")
        .unwrap()
        .coverage
        .all_proven());
    assert!(state
        .opaque_statements
        .iter()
        .all(|gap| gap.target.is_some()));
    for name in ["scratch_view", "scratch_projection"] {
        assert!(state.opaque_statements.iter().any(|gap| {
            gap.target
                .as_ref()
                .is_some_and(|(schema, target)| schema == "pg_temp" && target == name)
        }));
        assert!(state.relation("public", name).is_none());
    }
}

#[test]
fn view_binding_follow_up_keeps_ambiguity_at_creation_and_rename() {
    let state = replay_review_fixture("follow-up-view-uncertain.sql");
    let unscoped_creations = state
        .opaque_statements
        .iter()
        .filter(|gap| {
            gap.target.is_none() && gap.reason == "conditional view statement may execute"
        })
        .count();
    assert_eq!(unscoped_creations, 3);
    for name in ["known_path", "possible_destination"] {
        assert_eq!(
            state.omitted_relation_kind(&("public".into(), name.into())),
            Some(SchemaRelationKind::View),
            "{name}"
        );
    }
}

#[test]
fn qualified_rename_vacates_the_source_even_if_the_view_was_dropped() {
    let state = replay_review_fixture("follow-up-view-qualified.sql");
    let source = state.relation("public", "sample_view").unwrap();
    assert_eq!(source.kind, SchemaRelationKind::Table);
    let moved = state.relation("public", "moved").unwrap();
    assert!(!moved.view.as_ref().unwrap().has_proven_presence());
    assert_eq!(
        state.omitted_relation_kind(&("public".into(), "moved".into())),
        None
    );
}

#[test]
fn cascade_tracks_the_original_destination_after_a_second_rename() {
    let state = replay_review_fixture("follow-up-view-chain.sql");
    let replacement = state.relation("public", "earlier").unwrap();
    assert_eq!(replacement.kind, SchemaRelationKind::Table);
    assert!(state.relation("public", "later").is_none());
}

#[test]
fn conditional_creation_can_reuse_a_vacated_view_name() {
    let state = replay_review_fixture("follow-up-view-reused.sql");
    let child = state.relation("public", "child").unwrap();
    assert!(!child.view.as_ref().unwrap().has_proven_definition());
}

#[test]
fn proven_object_cascades_retire_rename_destinations() {
    let state = replay_review_fixture("replay-object-roots.sql");
    for name in ["type_moved", "function_moved", "server_moved"] {
        let table = state
            .relation("public", name)
            .unwrap_or_else(|| panic!("{name}"));
        assert_eq!(table.kind, SchemaRelationKind::Table, "{name}");
        assert!(table.coverage.columns.is_proven(), "{name}");
    }
}

#[test]
fn possible_rename_between_cascade_and_retry_prevents_vacancy_proof() {
    let state = replay_review_fixture("replay-changed-retry.sql");
    let child = state.relation("public", "child_view").unwrap();
    assert!(!child.view.as_ref().unwrap().has_proven_presence());
}

#[test]
fn role_schema_can_shadow_cascade_sources() {
    let mut mistaken = Vec::new();
    for (fixture, name) in [
        ("replay-shadowed-retry.sql", "child_view"),
        ("replay-shadowed-objects.sql", "type_moved"),
        ("replay-shadowed-objects.sql", "function_moved"),
    ] {
        let state = replay_review_fixture(fixture);
        if state.relation("public", name).is_some_and(|table| {
            table.kind == SchemaRelationKind::Table && table.coverage.columns.is_proven()
        }) {
            mistaken.push(name);
        }
    }
    assert!(mistaken.is_empty(), "{mistaken:?}");
}

#[test]
fn ambiguous_type_drop_retires_only_dependent_key_proofs() {
    let state = replay_review_fixture("replay-shadowed-type-key.sql");
    for name in ["items", "details"] {
        let coverage = &state.relation("public", name).unwrap().coverage;
        assert!(!coverage.columns.is_proven(), "{name}");
        assert!(!coverage.constraints.is_proven());
        assert!(!coverage.indexes.is_proven());
    }
    assert!(state
        .relation("public", "control")
        .unwrap()
        .coverage
        .constraints
        .is_proven());
}

#[test]
fn definite_function_create_after_shadowed_drop_has_fresh_identity() {
    let state = replay_review_fixture("replay-shadowed-function.sql");
    let function = state.functions.values().next().unwrap();
    assert!(function.has_proven_identity());
    assert!(function.comment.is_none());
}

#[test]
fn role_schema_creation_cannot_replace_the_fallback_definition() {
    let state = replay_review_fixture("replay-shadowed-recreate.sql");
    let (_, function) = state
        .functions
        .iter()
        .find(|(key, _)| key.schema == "public")
        .unwrap();
    assert!(!function.has_proven_identity());
}

#[test]
fn catalog_qualified_signature_restores_identity_after_shadowed_drop() {
    let state = replay_review_fixture("replay-money.sql");
    let function = state.functions.values().next().unwrap();
    assert!(function.has_proven_identity());
    assert!(function.comment.is_none());
}

#[test]
fn routine_recreation_uses_the_current_type_search_path() {
    for (fixture, proven) in [
        ("replay-status-shadow.sql", false),
        ("replay-status.sql", true),
    ] {
        let state = replay_review_fixture(fixture);
        let function = state.functions.values().next().unwrap();
        assert_eq!(function.has_proven_identity(), proven, "{fixture}");
        let view = state
            .relation("public", "responses")
            .unwrap()
            .view
            .as_ref()
            .unwrap();
        assert_eq!(view.has_proven_definition(), proven, "{fixture}");
    }
}

#[test]
fn conditional_type_drop_can_leave_a_view_bound_to_the_fallback_overload() {
    let before = replay_review_fixture("replay-status-before.sql");
    assert!(!before
        .functions
        .values()
        .next()
        .unwrap()
        .has_proven_identity());
    let state = replay_review_fixture("replay-status-fallback.sql");
    let relation = state.relation("public", "responses").unwrap();
    assert!(!relation.view.as_ref().unwrap().has_proven_definition());
}

#[test]
fn conditional_replacement_preserves_the_other_category_overload() {
    let state = replay_review_fixture("replay-overloads.sql");
    assert_eq!(state.functions.len(), 3);
    for (key, function) in &state.functions {
        assert_eq!(
            function.has_proven_definition(),
            key.argument_types[1] == "public.category",
            "{key:?}"
        );
    }
}

#[test]
fn potentially_dropped_row_type_can_expose_the_fallback_overload() {
    let state = replay_review_fixture("replay-row-overload.sql");
    let function = state.functions.values().next().unwrap();
    assert!(!function.has_proven_definition());
}
