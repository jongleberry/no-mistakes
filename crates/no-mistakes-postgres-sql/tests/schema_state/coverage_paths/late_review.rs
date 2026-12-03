use super::{fixture_dir, load_sql_files, SchemaState};

fn replay(file: &str) -> SchemaState {
    let files = load_sql_files(&fixture_dir("ddl-late-review"), &[file]);
    SchemaState::from_named_files(&[(&files[0].0, &files[0].1)])
}

#[test]
fn routine_typmods_and_comment_scope_follow_canonical_signatures() {
    let state = replay("01_routines.sql");
    for name in ["timed", "tagged"] {
        assert!(state.functions.keys().all(|key| key.name != name), "{name}");
    }
    let comments = state
        .functions
        .iter()
        .filter(|(key, _)| key.name == "annotated")
        .map(|(key, routine)| (&key.argument_types[0], routine.comment.as_deref()))
        .collect::<Vec<_>>();
    assert_eq!(comments.len(), 2);
    assert_eq!(comments[0].0, "comment_first.mood");
    assert_eq!(comments[0].1, Some("confirmed first"));
    assert_eq!(comments[1].0, "comment_second.mood");
    assert!(comments[1].1.is_none());
    for (name, comment) in [("recreated", None), ("retained", Some("same object"))] {
        let (_, routine) = state
            .functions
            .iter()
            .find(|(key, _)| key.name == name)
            .unwrap();
        assert!(routine.has_proven_identity(), "{name}");
        assert_eq!(routine.comment.as_deref(), comment, "{name}");
    }
}

#[test]
fn a_skipped_routine_drop_preserves_uncertainty_about_external_candidates() {
    let state = replay("03_external_routine_drop.sql");
    let function = state.functions.values().next().unwrap();
    assert!(!function.has_proven_identity());
    let external = state
        .relation("public", "external_routine_consumer")
        .unwrap();
    assert!(!external.view.as_ref().unwrap().has_proven_definition());
    let control = state
        .relation("public", "unrelated_routine_control")
        .unwrap();
    assert!(control.view.as_ref().unwrap().has_proven_definition());
}

#[test]
fn conditional_additions_follow_descendants_and_respect_only() {
    let state = replay("04_conditional_inheritance.sql");
    for name in ["conditional_parent", "conditional_child", "only_parent"] {
        let relation = state.relation("public", name).unwrap();
        assert!(!relation.coverage.columns.is_proven(), "{name}");
        assert!(!relation.coverage.constraints.is_proven(), "{name}");
        assert!(!relation.coverage.indexes.is_proven(), "{name}");
    }
    for name in ["only_child", "conditional_observer"] {
        assert!(
            state
                .relation("public", name)
                .unwrap()
                .coverage
                .all_proven(),
            "{name}"
        );
    }
}

#[test]
fn runtime_type_drop_withholds_matching_routines_across_candidate_schemas() {
    let state = replay("05_runtime_type_path.sql");
    for (schema, name, uncertain) in [
        ("public", "shared_mood", true),
        ("runtime_schema", "shared_mood", true),
        ("public", "separate_mood", false),
    ] {
        let item = &state.enums[&(schema.into(), name.into())];
        assert_eq!(!item.has_proven_values(), uncertain, "{schema}.{name}");
    }
    let routines = &state.functions;
    assert_eq!(routines.len(), 3);
    for (key, routine) in routines {
        assert_eq!(
            routine.has_proven_identity(),
            key.name == "uses_separate_mood",
            "{key:?}"
        );
    }
}

#[test]
fn conditional_column_drop_and_validation_track_inheritance_scope() {
    let state = replay("06_conditional_drops_and_validation.sql");
    for name in ["erased_parent", "erased_child"] {
        let relation = state.relation("public", name).unwrap();
        assert!(!relation.coverage.columns.is_proven(), "{name}");
        assert!(!relation.coverage.rls.is_proven(), "{name}");
        assert!(!relation.coverage.triggers.is_proven(), "{name}");
        assert!(relation.columns.iter().any(|column| column.name == "id"));
    }
    let consumer = state.relation("public", "erased_consumer").unwrap();
    assert!(!consumer.coverage.constraints.is_proven());
    for name in ["validation_root", "validation_child"] {
        let relation = state.relation("public", name).unwrap();
        assert!(!relation.coverage.constraints.is_proven(), "{name}");
        assert!(!relation.coverage.columns.is_proven(), "{name}");
        assert!(
            !relation.check_constraints["positive_id"].validated,
            "{name}"
        );
    }
    let control = state.relation("public", "erasure_observer").unwrap();
    assert!(control.coverage.all_proven());
    assert!(state.relation("public", "historically_absent").is_none());
}
