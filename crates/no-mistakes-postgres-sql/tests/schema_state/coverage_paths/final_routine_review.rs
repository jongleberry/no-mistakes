use super::{fixture_dir, load_sql_files, SchemaState};

#[test]
fn views_bind_regclass_literals_without_rewriting_query_relations() {
    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &["01_review_view_regclass.sql", "02_review_view_regclass.sql"],
    );
    let created = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    for (name, proven) in [
        ("cast_regclass_view", true),
        ("typed_regclass_view", true),
        ("bare_regclass_view", false),
        ("untracked_regclass_view", false),
        ("null_regclass_view", true),
        ("numeric_regclass_view", false),
    ] {
        assert_eq!(
            created
                .relation("public", name)
                .unwrap()
                .view
                .as_ref()
                .unwrap()
                .has_proven_definition(),
            proven,
            "{name}",
        );
    }
    let dropped = SchemaState::from_named_files(&[
        (&loaded[0].0, &loaded[0].1),
        (&loaded[1].0, &loaded[1].1),
    ]);
    for view in [
        "cast_regclass_view",
        "typed_regclass_view",
        "bare_regclass_view",
        "indirect_regclass_view",
    ] {
        assert!(dropped.relation("public", view).is_none(), "{view}");
    }
    assert!(dropped.relation("public", "null_regclass_view").is_some());
}

#[test]
fn function_renames_preserve_overloads_and_withhold_stale_definitions() {
    let state = replay("review_function_renames.sql");
    let integer = ["integer"];
    assert!(!state
        .functions
        .keys()
        .any(|key| key.name == "initial_name" && key.argument_types == integer));
    assert!(state.functions.iter().any(|(key, function)| {
        key.name == "initial_name"
            && key.argument_types == ["text"]
            && function.has_proven_identity()
    }));
    for name in [
        "renamed_function",
        "conditional_old",
        "conditional_new",
        "unknown_path_old",
        "unknown_path_new",
    ] {
        assert!(
            state
                .functions
                .iter()
                .any(|(key, function)| { key.name == name && !function.has_proven_identity() }),
            "{name}"
        );
    }
    for name in [
        "before_routine_rename",
        "after_routine_rename",
        "external_before_rename",
    ] {
        let relation = state.relation("public", name).unwrap();
        assert!(
            !relation.view.as_ref().unwrap().has_proven_definition(),
            "{name}"
        );
    }
}

#[test]
fn dropped_enums_withhold_column_and_partition_evidence_for_generated_array_names() {
    let state = replay("review_generated_enum_array_columns.sql");
    assert!(state
        .relation("public", "regular_array_refs")
        .unwrap()
        .columns
        .is_empty());
    for name in [
        "implicit_array_name",
        "array_name_collision",
        "clipped_array_name",
    ] {
        let relation = state.relation("public", name).unwrap();
        assert!(relation.primary_key.is_some());
        assert!(!relation.coverage.columns.is_proven());
        assert!(!relation.coverage.indexes.is_proven());
        assert!(!relation.coverage.constraints.is_proven());
    }
    assert!(state
        .relation("public", "unrelated_array_name_collision")
        .unwrap()
        .coverage
        .all_proven());
    for name in ["array_partition_scope", "array_partition_leaf"] {
        let relation = state.relation("public", name).unwrap();
        assert!(!relation.coverage.partitions.is_proven());
        assert!(!relation.coverage.columns.is_proven());
    }
}

fn replay(fixture: &str) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &[fixture]);
    SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)])
}
