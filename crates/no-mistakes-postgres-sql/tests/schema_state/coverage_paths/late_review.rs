use super::{fixture_dir, load_sql_files, SchemaState};

fn replay(file: &str) -> SchemaState {
    let files = load_sql_files(&fixture_dir("ddl-late-review"), &[file]);
    SchemaState::from_named_files(&[(&files[0].0, &files[0].1)])
}

#[test]
fn routine_typmods_and_comment_scope_follow_canonical_signatures() {
    let files = load_sql_files(
        &fixture_dir("ddl-late-review"),
        &["00_routine_signatures.sql", "01_routines.sql"],
    );
    let before = SchemaState::from_named_files(&[(&files[0].0, &files[0].1)]);
    let state =
        SchemaState::from_named_files(&[(&files[0].0, &files[0].1), (&files[1].0, &files[1].1)]);
    for (name, signature) in [("timed", "interval"), ("tagged", "bit varying")] {
        assert!(
            before.functions.iter().any(|(key, routine)| {
                key.name == name
                    && key.argument_types == [signature]
                    && routine.has_proven_identity()
            }),
            "{name}"
        );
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
    for name in ["conditional_parent", "conditional_child"] {
        let relation = state.relation("public", name).unwrap();
        assert!(!relation.coverage.columns.is_proven(), "{name}");
        assert!(!relation.coverage.constraints.is_proven(), "{name}");
        assert!(!relation.coverage.indexes.is_proven(), "{name}");
    }
    let only_parent = state.relation("public", "only_parent").unwrap();
    assert!(only_parent.coverage.columns.is_proven());
    assert!(!only_parent.coverage.constraints.is_proven());
    assert!(only_parent.coverage.indexes.is_proven());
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

#[test]
fn partial_metadata_mutations_do_not_invent_historical_owners() {
    let state = replay("09_partial_metadata.sql");
    let table = state.relation("public", "external_policy_table").unwrap();
    assert_eq!(table.policies.len(), 1);
    assert!(table.policies.contains_key("modeled_policy"));
    assert!(table.triggers.is_empty());
    assert!(table.indexes.is_empty());
    assert!(!state
        .sequences
        .contains_key(&("public".into(), "historical_comment_target".into())));
    assert!(
        state.sequences[&("public".into(), "historical_sequence".into())]
            .owned_by
            .is_none()
    );
    assert_eq!(
        state.sequences[&("public".into(), "modeled_sequence".into())].owned_by,
        Some(("public".into(), "external_policy_table".into(), "id".into()))
    );
}

#[test]
fn catalog_type_aliases_share_one_routine_identity() {
    let state = replay("10_catalog_array_signature.sql");
    assert_eq!(state.functions.len(), 1);
    let (key, routine) = state.functions.iter().next().unwrap();
    assert_eq!(key.name, "native_array");
    assert_eq!(key.argument_types, ["integer[]"]);
    assert_eq!(routine.comment.as_deref(), Some("canonical array"));
}

#[test]
fn legacy_column_facts_remain_locally_defined() {
    let path = fixture_dir("ddl-late-review").join("legacy_column.json");
    let raw = std::fs::read_to_string(path).unwrap();
    let column: no_mistakes_postgres_sql::SchemaColumn = serde_json::from_str(&raw).unwrap();
    assert_eq!(column.name, "id");
    assert!(column.local);
    assert_eq!(column.inheritance_count, 0);
}

#[test]
fn built_in_alter_types_are_independent_of_runtime_search_path() {
    let state = replay("11_builtin_type_replay.sql");
    let root = state.relation("public", "omitted_column_parent").unwrap();
    let child = state.relation("public", "omitted_column_child").unwrap();
    assert_eq!(root.columns[0].data_type, "bigint");
    assert!(!child.coverage.columns.is_proven());
    assert!(child.columns.is_empty());

    let relation = state.relation("public", "builtin_type_replay").unwrap();
    assert!(relation.coverage.columns.is_proven());
    let types = relation
        .columns
        .iter()
        .map(|column| column.data_type.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        types,
        [
            "character varying(7)",
            "bit(5)",
            "numeric(6,-2)",
            "timestamp(3) without time zone",
            "time(2) without time zone",
        ]
    );
}

#[test]
fn conditional_object_mutations_withhold_key_trigger_and_comment_evidence() {
    let state = replay("12_conditional_object_facts.sql");
    let reference = state.relation("public", "implicit_reference").unwrap();
    assert!(!reference.coverage.constraints.is_proven());
    assert!(reference.foreign_keys.is_empty());
    assert!(reference.coverage.columns.is_proven());
    // Older saved coverage omitted the independent comment fields.
    let saved = serde_json::to_value(&reference.coverage).unwrap();
    assert!(saved.get("table_comments").is_none());
    assert!(saved.get("column_comments").is_none());
    let restored: no_mistakes_postgres_sql::RelationCoverage =
        serde_json::from_value(saved).unwrap();
    assert!(restored.table_comments.is_proven());
    assert!(restored.column_comments.is_proven());

    let (_, routine) = state
        .functions
        .iter()
        .find(|(key, _)| key.name == "optional_annotation")
        .unwrap();
    assert!(!routine.has_proven_identity());
    assert!(routine.comment.is_none());

    let triggered = state.relation("public", "optional_trigger_target").unwrap();
    assert!(!triggered.coverage.triggers.is_proven());
    assert_eq!(
        triggered.triggers["candidate"].function.name,
        "original_trigger"
    );
    assert!(triggered.coverage.columns.is_proven());
}
