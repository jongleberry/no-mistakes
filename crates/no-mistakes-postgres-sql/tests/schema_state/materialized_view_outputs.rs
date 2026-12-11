use super::{fixture_dir, load_sql_files, SchemaState};
use no_mistakes_postgres_sql::schema_state::{SchemaFunction, SchemaFunctionKey};
use std::path::Path;

#[test]
fn materialized_view_withholds_proof_for_an_arity_only_match() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-auxiliary-replay"),
        &["arity-proof-01-visible.sql", "arity-proof-03-views.sql"],
    );
    let state = SchemaState::from_named_files(&[
        (&loaded[0].0, &loaded[0].1),
        (&loaded[1].0, &loaded[1].1),
    ]);
    for name in ["filtered_jobs", "full_arity_filtered_jobs"] {
        let view = state.relation("public", name).unwrap();
        assert_eq!(
            view.view.as_ref().unwrap().definition_gap().as_deref(),
            Some("unbound function call extensions.is_active"),
            "{name}"
        );
        assert!(!view.coverage.columns.is_proven());
    }
    let typed = state.relation("public", "typed_filtered_jobs").unwrap();
    assert!(typed.view.as_ref().unwrap().has_proven_definition());
    assert_eq!(typed.columns[0].data_type, "bigint");
}

#[test]
fn materialized_view_proof_requires_a_compatible_routine_signature() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-auxiliary-replay"),
        &["materialized-view-routine-signatures.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    for (view, routine) in [
        ("incompatible_overload", "extensions.is_active"),
        ("incompatible_arity", "extensions.is_enabled"),
        ("variadic_arity", "extensions.any_active"),
        ("empty_variadic", "extensions.any_active"),
        ("ambiguous_defaults", "public.is_active"),
        ("unknown_ambiguous_defaults", "public.ready"),
        ("unsupported_null_treatment", "pg_catalog.count"),
        ("ordered_count", "count"),
        ("qualified_ordered_count", "pg_catalog.count"),
        ("no_count_argument", "count"),
        ("no_qualified_count_argument", "pg_catalog.count"),
    ] {
        let relation = state.relation("public", view).unwrap();
        assert_eq!(
            relation.view.as_ref().unwrap().definition_gap(),
            Some(format!("unbound function call {routine}")),
            "{view}"
        );
        assert!(!relation.coverage.columns.is_proven(), "{view}");
    }
    for view in ["matching_overload", "default_argument"] {
        let matching = state.relation("public", view).unwrap();
        assert!(
            matching.view.as_ref().unwrap().has_proven_definition(),
            "{view}"
        );
        assert_eq!(matching.columns[0].data_type, "bigint", "{view}");
    }
}

#[test]
fn materialized_view_definitions_preserve_output_names_and_types() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-materialized-view-shape/fixture/migration-replay/migrations",
    );
    let loaded = load_sql_files(&fixture, &["00_guard.sql", "01_views.sql"]);
    for migrations in [&loaded[1..], loaded.as_slice()] {
        let files: Vec<_> = migrations
            .iter()
            .map(|(name, facts)| (name.as_str(), facts))
            .collect();
        let state = SchemaState::from_named_files(&files);
        for (view, name, data_type) in [
            ("rebuilt", "id", "integer"),
            ("cte_widgets", "id", "integer"),
            ("over_view", "id", "integer"),
            ("cast_widgets", "id", "bigint"),
            ("filtered", "total", "bigint"),
            ("combined", "total", "integer"),
            ("explicit_count", "total", "bigint"),
        ] {
            let relation = state.relation("public", view).unwrap();
            assert!(
                relation.view.as_ref().unwrap().has_proven_definition(),
                "{view}"
            );
            assert!(relation.coverage.columns.is_proven(), "{view}");
            let [column] = relation.columns.as_slice() else {
                panic!("{view} should have one output column");
            };
            assert_eq!(
                (column.name.as_str(), column.data_type.as_str()),
                (name, data_type),
                "{view}"
            );
        }
        for view in ["unresolved_function", "uncertain_count"] {
            let relation = state.relation("public", view).unwrap();
            assert!(
                !relation.view.as_ref().unwrap().has_proven_definition(),
                "{view}"
            );
            assert!(!relation.coverage.columns.is_proven(), "{view}");
        }
    }
}

#[test]
fn replayed_routine_serialization_retains_omittable_inputs() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-auxiliary-replay"),
        &["materialized-view-routine-signatures.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    for (schema, defaulted_inputs) in [("public", Some(1)), ("extensions", None)] {
        let original = &state.functions[&SchemaFunctionKey {
            schema: schema.into(),
            name: "is_active".into(),
            argument_types: vec!["integer".into()],
        }];
        let value = serde_json::to_value(original).unwrap();
        let defaulted_inputs = defaulted_inputs.map(serde_json::Value::from);
        assert_eq!(
            value.get("defaulted_inputs"),
            defaulted_inputs.as_ref(),
            "{schema}"
        );
        let decoded: SchemaFunction = serde_json::from_value(value).unwrap();
        assert_eq!(&decoded, original);
    }
}

#[test]
fn view_output_evidence_respects_creation_types_and_later_column_renames() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-auxiliary-replay"),
        &["view-output-binding.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let catalog = state.relation("public", "catalog_cast").unwrap();
    assert!(catalog.coverage.columns.is_proven());
    assert_eq!(catalog.columns[0].data_type, "text");
    assert!(catalog.columns[0].enum_type.is_none());

    let shadowed = state.relation("public", "shadowed_cast").unwrap();
    assert!(!shadowed.coverage.columns.is_proven());
    let application = state.relation("public", "application_cast").unwrap();
    assert!(!application.coverage.columns.is_proven());
    let temp_shadowed = state.relation("public", "temp_shadowed_cast").unwrap();
    assert!(!temp_shadowed.coverage.columns.is_proven());

    let fixed = state.relation("public", "fixed_casts").unwrap();
    assert!(fixed.coverage.columns.is_proven());
    assert_eq!(fixed.columns[0].data_type, "integer");
    assert_eq!(fixed.columns[1].data_type, "integer[]");
    assert_eq!(fixed.columns[2].data_type, "character varying");

    let renamed = state.relation("public", "renamed_output").unwrap();
    assert_eq!(renamed.columns[0].name, "widget_id");
    let definition = renamed.view.as_ref().unwrap();
    assert!(definition.has_proven_definition());
    assert!(definition.definition.contains("id AS widget_id"));
    assert!(definition.definition.contains("ORDER BY 1"));

    let grouped = state.relation("public", "renamed_grouped").unwrap();
    assert_eq!(grouped.columns[0].name, "widget_id");
    assert!(!grouped.view.as_ref().unwrap().has_proven_definition());
    let computed = state.relation("public", "renamed_computed").unwrap();
    assert!(!computed.coverage.columns.is_proven());
    let computed_definition = computed.view.as_ref().unwrap();
    assert!(computed_definition.has_proven_definition());
    assert!(computed_definition
        .definition
        .contains("id + 1 AS widget_id"));
    for name in ["renamed_union", "renamed_unbound"] {
        let relation = state.relation("public", name).unwrap();
        assert!(!relation.view.as_ref().unwrap().has_proven_definition());
    }
    let ambiguous = state.relation("public", "ambiguous_source").unwrap();
    assert_eq!(ambiguous.columns[0].name, "distinct_id");
}

#[test]
fn unknown_creation_search_path_withholds_shadowable_casts() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-auxiliary-replay"),
        &["view-output-unknown-path.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let unknown = state.relation("public", "unknown_cast").unwrap();
    assert!(!unknown.coverage.columns.is_proven());
    let fixed = state.relation("public", "unknown_fixed_cast").unwrap();
    assert_eq!(fixed.columns[0].data_type, "integer");
}

#[test]
fn view_output_proof_respects_system_relation_precedence() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-auxiliary-replay"),
        &["view-output-binding.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let system = state.relation("public", "system_oid").unwrap();
    let view = system.view.as_ref().unwrap();
    assert!(!system.coverage.columns.is_proven());
    assert!(!view.has_proven_definition());
    assert_eq!(
        view.unresolved_source_path().unwrap(),
        ["pg_temp", "pg_catalog", "public"]
    );
    for name in ["qualified_application_oid", "application_oid_first"] {
        let application = state.relation("public", name).unwrap();
        assert!(application.coverage.columns.is_proven(), "{name}");
        assert_eq!(application.columns[0].data_type, "uuid", "{name}");
    }
}
