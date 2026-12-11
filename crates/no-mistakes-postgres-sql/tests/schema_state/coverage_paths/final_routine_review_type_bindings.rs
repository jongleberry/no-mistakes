#[test]
fn a_proven_drop_excludes_an_owner_until_unmodeled_ddl_reintroduces_it() {
    let state = replay("column_type_uncertainty.sql");
    let proven = &state.relation("public", "after_drop").unwrap().columns[0];
    assert_eq!(
        proven.enum_type,
        Some(("public".into(), "retired_state".into()))
    );
    assert!(proven.type_uncertainty.is_none());
    let uncertain = &state
        .relation("public", "after_unmodeled_ddl")
        .unwrap()
        .columns[0];
    assert_eq!(
        uncertain
            .type_uncertainty
            .as_ref()
            .unwrap()
            .possible_schemas
            .shadowed_enum()
            .unwrap(),
        ["audit", "public"]
    );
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
        "relocated_array_name",
        "twice_relocated_array_name",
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

#[test]
fn quoted_sql_type_alias_resolves_through_the_active_path() {
    let state = replay("review_quoted_type_alias.sql");
    let table = state.relation("public", "typed_values").unwrap();
    assert!(table.coverage.columns.is_proven());
    assert_eq!(
        table
            .columns
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>(),
        ["keyword_alias"]
    );
    assert_eq!(table.columns[0].data_type, "integer");
    assert!(state.relation("public", "quoted_type_view").is_none());
}

#[test]
fn type_binding_distinguishes_builtin_syntax_and_shadowable_names() {
    let state = replay("review_shadowable_builtin_names.sql");
    let columns = &state.relation("public", "known_type_path").unwrap().columns;
    assert_eq!(
        columns
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>(),
        [
            "syntax_type",
            "catalog_type",
            "qualified_alias",
            "temporal_syntax",
            "bit_syntax"
        ],
    );
    let type_target = state.relation("public", "unknown_alter_target").unwrap();
    assert!(type_target
        .columns
        .iter()
        .all(|column| column.name != "unknown_column"));
    assert!(!type_target.coverage.columns.is_proven());
    assert!(state.relation("public", "unknown_type_path").is_none());
    let independent = state.relation("public", "independent_type_path").unwrap();
    assert!(independent.coverage.columns.is_proven());
    assert_eq!(independent.columns.len(), 4);
}

#[test]
fn bpchar_routine_signatures_follow_catalog_visibility() {
    let state = replay("review_bpchar_routine_signature.sql");
    assert!(!state
        .functions
        .keys()
        .any(|key| key.name == "drop_character"));
    assert!(!state
        .functions
        .keys()
        .any(|key| key.name == "drop_character_array"));
    let routine_key = state
        .functions
        .keys()
        .find(|key| key.name == "keep_character")
        .unwrap();
    assert_eq!(routine_key.argument_types, ["character"]);
    assert!(state.functions[routine_key].has_proven_identity());
}

#[test]
fn function_style_oid_boolean_and_typed_enum_dependencies_drive_cascades() {
    let sql = load_sql_files(
        &fixture_dir("review-routine-native-binds"),
        &["1_setup.sql", "2_drop.sql"],
    );
    let before = SchemaState::from_named_files(&[(&sql[0].0, &sql[0].1)]);
    let dropped = [
        "function_form_oid_pointer",
        "boolean_literal_caller",
        "enum_typed_literal_body",
        "nested_enum_array_body",
        "internal_catalog_array",
        "modifier_signature",
    ];
    for name in dropped {
        assert!(
            before
                .functions
                .iter()
                .any(|(key, function)| { key.name == name && function.has_proven_identity() }),
            "{name}"
        );
    }
    let modifier_signature = before
        .functions
        .keys()
        .find(|key| key.name == "modifier_signature")
        .unwrap();
    assert_eq!(
        modifier_signature.argument_types,
        [
            "time without time zone",
            "timestamp with time zone",
            "numeric",
            "character",
            "character varying",
            "bit",
            "bit varying",
        ],
    );
    let after = SchemaState::from_named_files(&[(&sql[0].0, &sql[0].1), (&sql[1].0, &sql[1].1)]);
    for name in dropped {
        assert!(
            !after.functions.keys().any(|key| key.name == name),
            "{name}"
        );
    }
    for (name, expected) in [
        ("unqualified_regproc_pointer", false),
        ("unresolved_regclass_pointer", true),
    ] {
        let definition = after
            .functions
            .iter()
            .find(|(key, _)| key.name == name)
            .unwrap()
            .1;
        assert_eq!(definition.has_proven_identity(), expected, "{name}");
    }
}
