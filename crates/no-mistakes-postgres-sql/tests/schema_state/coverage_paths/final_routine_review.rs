use super::{fixture_dir, load_sql_files, SchemaState};

#[test]
fn column_enum_bindings_keep_possible_owners_until_cascade() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-array-columns/fixture/search-path-type-shadow");
    let files = load_sql_files(&fixture, &["01_accounts.sql", "02_drop.sql"]);
    let state = SchemaState::from_named_files(&[(&files[0].0, &files[0].1)]);
    let accounts = state.relation("public", "accounts").unwrap();
    assert_eq!(
        accounts.columns[0].possible_type_schemas,
        ["audit", "public"]
    );
    assert_eq!(accounts.columns[0].enum_type, None);
    assert_eq!(
        accounts.columns[1].enum_type,
        Some(("public".into(), "account_state".into()))
    );
    let history = state.relation("public", "account_history").unwrap();
    for column in &history.columns[1..] {
        assert_eq!(column.possible_type_schemas, ["audit", "public"]);
        assert_eq!(column.enum_type, None);
    }

    let state =
        SchemaState::from_named_files(&[(&files[0].0, &files[0].1), (&files[1].0, &files[1].1)]);
    let accounts = state.relation("public", "accounts").unwrap();
    assert!(!accounts.coverage.columns.is_proven());
    assert_eq!(accounts.columns.len(), 1);
    assert_eq!(accounts.columns[0].name, "states");
}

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
        ("no_object_regclass_view", true),
        ("quoted_dash_regclass_view", true),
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
        "quoted_dash_regclass_view",
    ] {
        assert!(dropped.relation("public", view).is_none(), "{view}");
    }
    for view in ["null_regclass_view", "no_object_regclass_view"] {
        assert!(dropped.relation("public", view).is_some(), "{view}");
    }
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

fn replay(fixture: &str) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &[fixture]);
    SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)])
}

#[test]
fn a_later_overload_cannot_supply_the_binding_of_an_existing_check() {
    let state = replay("review_check_binding_time.sql");
    for name in ["checks", "inherited", "copied"] {
        let table = state.relation("check_overload", name).unwrap();
        assert!(!table.coverage.constraints.is_proven(), "{name}");
        assert!(table.coverage.columns.is_proven(), "{name}");
        assert_eq!(
            table
                .check_constraints
                .keys()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            ["checks_id_check"],
            "{name}"
        );
    }
}

#[test]
fn routine_oid_constants_bind_in_sql_standard_bodies_and_defaults() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-review-routine-oid"),
        &["1_setup.sql", "2_drop.sql"],
    );
    let before = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    for name in ["bound_by_oid", "bound_oid_default"] {
        assert!(before.functions.keys().any(|key| key.name == name));
    }
    let after = SchemaState::from_named_files(&[
        (&loaded[0].0, &loaded[0].1),
        (&loaded[1].0, &loaded[1].1),
    ]);
    for name in ["bound_by_oid", "bound_oid_default"] {
        assert!(
            !after.functions.keys().any(|key| key.name == name),
            "{name}"
        );
    }
    for name in [
        "oid_name_candidate",
        "oid_signature_candidate",
        "oid_numeric_candidate",
        "oid_null_control",
        "oid_sentinel_control",
        "oid_zero_control",
        "oid_string_control",
    ] {
        let proven = after
            .functions
            .iter()
            .find(|(key, _)| key.name == name)
            .unwrap()
            .1
            .has_proven_identity();
        assert_eq!(proven, name.ends_with("_control"), "{name}");
    }
}

#[test]
fn physical_numeric_and_time_aliases_bind_to_enums_before_catalog_types() {
    let state = replay("review_physical_alias_lookup.sql");
    let columns = &state
        .relation("public", "physical_aliases")
        .unwrap()
        .columns;
    assert_eq!(columns.len(), 9);
    for (column, type_name) in columns
        .iter()
        .zip(["int2", "int4", "float4", "float8", "timetz"])
    {
        assert_eq!(
            column
                .enum_type
                .as_ref()
                .map(|(schema, name)| (schema.as_str(), name.as_str())),
            Some(("alias_lookup", type_name))
        );
    }
    assert!(columns[5..].iter().all(|column| column.enum_type.is_none()));
}
