use super::{fixture_dir, load_sql_files, SchemaState};

#[test]
fn column_enum_bindings_keep_possible_owners_until_cascade() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-array-columns/fixture/search-path-type-shadow");
    let files = load_sql_files(&fixture, &["01_accounts.sql", "02_drop.sql"]);
    let state = SchemaState::from_named_files(&[(&files[0].0, &files[0].1)]);
    let accounts = state.relation("public", "accounts").unwrap();
    assert_eq!(
        accounts.columns[0]
            .type_uncertainty
            .as_ref()
            .unwrap()
            .possible_schemas
            .shadowed_enum()
            .unwrap(),
        ["audit", "public"]
    );
    assert_eq!(accounts.columns[0].enum_type, None);
    assert_eq!(
        accounts.columns[1].enum_type,
        Some(("public".into(), "account_state".into()))
    );
    let history = state.relation("public", "account_history").unwrap();
    for column in &history.columns[1..] {
        assert_eq!(
            column
                .type_uncertainty
                .as_ref()
                .unwrap()
                .possible_schemas
                .shadowed_enum()
                .unwrap(),
            ["audit", "public"]
        );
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
fn column_type_changes_replace_the_declaration_time_candidates() {
    use no_mistakes_postgres_sql::schema_state::PossibleTypeSchemas;

    let state = replay("column_type_uncertainty.sql");
    let table = state.relation("public", "records").unwrap();
    let [(outside, outside_type), (shadowed, shadowed_type)] =
        ["outside", "shadowed"].map(|name| {
            let column = table
                .columns
                .iter()
                .find(|column| column.name == name)
                .unwrap();
            (column, column.type_uncertainty.as_ref().unwrap())
        });
    assert_eq!(
        outside_type.possible_schemas,
        PossibleTypeSchemas::Unresolved(Some(vec!["audit".into(), "public".into()]))
    );
    assert_eq!(
        shadowed_type.possible_schemas.shadowed_enum().unwrap(),
        ["audit", "public"]
    );
    assert!(outside_type.origin.line > outside.provenance.line);
    assert!(shadowed_type.origin.line > shadowed.provenance.line);

    let known = table
        .columns
        .iter()
        .find(|column| column.name == "known")
        .unwrap();
    assert!(known.type_uncertainty.is_none());
    assert_eq!(
        known.enum_type,
        Some(("public".into(), "record_state".into()))
    );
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

include!("final_routine_review_type_bindings.rs");

include!("final_routine_review_expression_bindings.rs");
