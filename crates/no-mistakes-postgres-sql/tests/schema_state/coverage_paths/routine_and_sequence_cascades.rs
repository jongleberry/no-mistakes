#[test]
fn routine_cascade_follows_proven_body_and_partition_dependencies() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["review_routine_cascades.sql"]);
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    for name in ["routine_partitioned", "routine_partition"] {
        assert!(state.relation("public", name).is_none(), "{name}");
    }
    assert!(state
        .relation("public", "routine_ordinary")
        .unwrap()
        .coverage
        .all_proven());
    assert_eq!(
        state
            .functions
            .keys()
            .map(|key| key.name.as_str())
            .collect::<Vec<_>>(),
        ["review_text_body"]
    );
    let overload = state.relation("public", "external_overload").unwrap();
    assert_eq!(overload.check_constraints.len(), 1);
    assert!(!overload.coverage.constraints.is_proven());
}

#[test]
fn serial_copy_default_does_not_outlive_the_owned_sequence() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["review_copied_serial.sql"]);
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let copied = state.relation("public", "serial_copy").unwrap();
    assert!(copied.coverage.columns.is_proven());
    assert!(copied.columns[0].default_expression.is_none());
    let unrelated = state.relation("public", "serial_plain").unwrap();
    assert_eq!(
        unrelated.columns[0].default_expression.as_deref(),
        Some("10")
    );
}

#[test]
fn relation_cascade_reaches_bound_sql_bodies_and_their_dependent_defaults() {
    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &["routine_relation_cascades.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    assert!(
        state.opaque_statements.is_empty(),
        "{:?}",
        state.opaque_statements
    );
    let schema = "routine_cascade";
    assert_eq!(
        state
            .functions
            .keys()
            .map(|key| key.name.as_str())
            .collect::<Vec<_>>(),
        ["quoted_id", "unqualified_id"]
    );
    let consumer = state.relation(schema, "consumer").unwrap();
    assert!(consumer.coverage.all_proven());
    assert_eq!(
        consumer
            .columns
            .iter()
            .map(|column| column.default_expression.as_deref())
            .collect::<Vec<_>>(),
        [None, None]
    );
    let uncertain = state.relation(schema, "uncertain_consumer").unwrap();
    assert!(!uncertain.coverage.columns.is_proven());
    assert!(uncertain.columns[0].default_expression.is_some());
    let quoted = state.relation(schema, "quoted_consumer").unwrap();
    assert!(quoted.coverage.all_proven());
    assert!(quoted.columns[0].default_expression.is_some());
}

#[test]
fn implicit_builtin_regclass_defaults_lose_coverage_only_for_the_dropped_target() {
    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &["implicit_relation_regclass.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    assert!(
        state.opaque_statements.is_empty(),
        "{:?}",
        state.opaque_statements
    );
    let schema = "builtin_dependency";
    let defaults = state.relation(schema, "has_defaults").unwrap();
    assert!(!defaults.coverage.columns.is_proven());
    assert!(defaults.coverage.indexes.is_proven());
    for name in ["custom_default", "other_default"] {
        let unchanged = state.relation(schema, name).unwrap();
        assert!(unchanged.coverage.all_proven(), "{name}");
        assert!(unchanged.columns[0].default_expression.is_some());
    }
}
