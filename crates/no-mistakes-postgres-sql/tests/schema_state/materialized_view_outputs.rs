use super::{fixture_dir, load_sql_files, SchemaState};
use std::path::Path;

#[path = "materialized_view_outputs/serialization.rs"]
mod serialization;
#[path = "materialized_view_outputs/source_binding.rs"]
mod source_binding;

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
fn declared_columns_preserve_qualified_grouping_and_filtered_count_types() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-materialized-view-shape/fixture/grouped-view-outputs",
    );
    let loaded = load_sql_files(&fixture, &["migrations.sql"]);
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let keys = state.relation("public", "batch_keys").unwrap();
    assert!(keys.coverage.columns.is_proven());
    assert_eq!(
        keys.columns
            .iter()
            .map(|column| (column.name.as_str(), column.data_type.as_str()))
            .collect::<Vec<_>>(),
        [("key_id", "integer"), ("total", "bigint")]
    );
    let view = keys.view.as_ref().unwrap();
    assert!(view.has_proven_definition());
    assert!(view.definition.ends_with("GROUP BY b.batch_id"));
    let gap = |name| {
        let relation = state.relation("public", name).unwrap();
        relation.view.as_ref().unwrap().definition_gap()
    };
    assert_eq!(gap("batch_ordinal"), None);
    assert!(gap("batch_math")
        .unwrap()
        .contains("unsupported GROUP BY expression"));
    for name in [
        "batch_math_first",
        "batch_alias_first",
        "batch_rollup",
        "batch_cube",
        "batch_sets",
    ] {
        assert!(
            gap(name).unwrap().contains("may change GROUP BY binding"),
            "{name}"
        );
    }
    let labels = state.relation("public", "batch_labels").unwrap();
    assert!(!labels.coverage.columns.is_proven());
    assert!(!labels.view.as_ref().unwrap().has_proven_definition());
}

#[test]
fn grouped_view_rename_keeps_non_key_outputs_but_rejects_a_renamed_bare_key() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-materialized-view-shape/fixture/migration-renames");
    let loaded = load_sql_files(&fixture, &["migrations.sql"]);
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let counts = state.relation("public", "grouped_counts").unwrap();
    let view = counts.view.as_ref().unwrap();
    assert!(view.has_proven_definition());
    assert_eq!(counts.columns[1].name, "item_count");
    assert!(view.definition.contains("count(*) AS item_count"));
    assert!(view.definition.ends_with("GROUP BY id"));

    let ids = state.relation("public", "grouped_ids").unwrap();
    assert_eq!(ids.columns[0].name, "widget_id");
    assert!(!ids.view.as_ref().unwrap().has_proven_definition());
}

#[test]
fn materialized_view_resolves_unique_implicit_argument_widening() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-auxiliary-replay"),
        &["materialized-view-routine-widening.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    for view in [
        "sole_bigint",
        "smallint_to_int",
        "int_to_numeric",
        "widened_defaulted",
        "widened_over_incompatible",
        "preferred_double",
        "exact_count_tiebreak",
        "varchar_to_text",
        "date_to_timestamptz",
        "cidr_to_inet",
        "int_to_oid",
    ] {
        let relation = state.relation("public", view).unwrap();
        let meta = relation.view.as_ref().unwrap();
        assert!(
            meta.has_proven_definition(),
            "{view}: {:?}",
            meta.definition_gap()
        );
        assert!(relation.coverage.columns.is_proven(), "{view}");
        assert_eq!(relation.columns[0].data_type, "bigint", "{view}");
    }
    for (view, routine) in [
        ("narrow_rejected", "public.narrow_only"),
        ("bool_rejected", "public.is_active"),
        ("text_rejected", "public.is_active"),
        ("ambiguous_numeric", "public.ambig_num"),
        ("ambiguous_preferred", "public.ambig_pref"),
        ("ambiguous_regclass", "public.ambig_reg"),
        ("ambiguous_exact_tie", "public.ambig_exact"),
        ("ambiguous_default_tie", "public.ambig_default"),
        ("polymorphic_guarded", "public.poly_guard"),
        ("domain_guarded", "public.domain_guard"),
        ("variadic_guarded", "public.variadic_guard"),
        ("opaque_guarded", "public.opaque_guard"),
        ("mixed_calls_unbound", "public.is_active"),
        ("array_guarded", "public.arr_guard"),
    ] {
        let relation = state.relation("public", view).unwrap();
        let meta = relation.view.as_ref().unwrap();
        assert_eq!(
            meta.definition_gap(),
            Some(format!("unbound function call {routine}")),
            "{view}"
        );
        assert!(!relation.coverage.columns.is_proven(), "{view}");
    }
    let drops = load_sql_files(
        &fixture_dir("ddl-auxiliary-replay"),
        &["materialized-view-routine-widening-drops.sql"],
    );
    let drop_state = SchemaState::from_named_files(&[(&drops[0].0, &drops[0].1)]);
    for uncertain_view in [
        "drop_widened_survives_uncertain",
        "untracked_drop_uncertain",
    ] {
        let relation = drop_state.relation("public", uncertain_view).unwrap();
        let meta = relation.view.as_ref().unwrap();
        assert!(!meta.has_proven_presence(), "{uncertain_view}");
        assert!(!meta.has_proven_definition(), "{uncertain_view}");
        assert!(!relation.coverage.columns.is_proven(), "{uncertain_view}");
    }
}

#[test]
fn materialized_view_widening_guards_domain_variadic_name_and_char() {
    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &["view_routine_widening_guards.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    for (view, routine) in [
        ("domain_cast_conflict", "public.job_id"),
        ("defaulted_variadic_conflict", "public.match_job"),
    ] {
        let relation = state.relation("public", view).unwrap();
        let meta = relation.view.as_ref().unwrap();
        assert_eq!(
            meta.definition_gap(),
            Some(format!("unbound function call {routine}")),
            "{view}"
        );
        assert!(!meta.has_proven_definition(), "{view}");
        assert!(!relation.coverage.columns.is_proven(), "{view}");
    }
    for view in [
        "name_implicit_text",
        "internal_char_widened",
        "jobs_view",
        "job_seq_view",
    ] {
        let relation = state.relation("public", view).unwrap();
        let meta = relation.view.as_ref().unwrap();
        assert!(
            meta.has_proven_definition(),
            "{view}: {:?}",
            meta.definition_gap()
        );
        assert!(relation.coverage.columns.is_proven(), "{view}");
        assert_eq!(relation.columns[0].data_type, "bigint", "{view}");
    }
    let name_meta = state
        .relation("public", "name_implicit_text")
        .unwrap()
        .view
        .as_ref()
        .unwrap();
    assert!(name_meta
        .function_candidates
        .iter()
        .any(|key| key.name == "matches" && key.argument_types == ["text", "bigint"]));
    assert!(!name_meta
        .function_candidates
        .iter()
        .any(|key| key.name == "matches"
            && key.argument_types == ["character varying", "double precision"]));
}
