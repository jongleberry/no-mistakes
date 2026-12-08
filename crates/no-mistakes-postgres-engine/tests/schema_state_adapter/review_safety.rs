use super::{load_state, SchemaCatalog, SchemaState};

#[test]
fn an_omitted_routine_makes_only_its_selected_catalog_partial() {
    use no_mistakes_postgres_engine::CatalogCoverage;

    let state = load_state("edge-cases", &["review_routine_catalog_coverage.sql"]);
    for schema in [None, Some("internal_routines")] {
        let catalog = SchemaCatalog::from_schema_state(&state, schema).unwrap();
        assert_eq!(catalog.coverage(), CatalogCoverage::Partial);
        assert!(catalog
            .functions()
            .all(|function| function.name != "audit_caller"));
    }
    let public = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    assert_eq!(public.coverage(), CatalogCoverage::Complete);
}

fn replay(file: &str) -> SchemaState {
    load_state("ddl-review-safety", &[file])
}

#[test]
fn column_rename_withholds_policies_on_other_tables_that_read_the_column() {
    let state = replay("1_known_path.sql");
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    assert!(catalog
        .relation_row_security("review_policy_target")
        .is_none());
    assert!(catalog
        .relation_row_security("review_policy_control")
        .is_some());
}

#[test]
fn unicode_trigger_comments_keep_the_decoded_text() {
    let state = replay("5_unicode_trigger_comment.sql");
    let source = state.relation("public", "review_policy_source").unwrap();
    assert_eq!(
        source.triggers["review_trigger"].comment.as_deref(),
        Some("café")
    );
}

#[test]
fn unresolved_replacements_invalidate_dependencies_and_keep_consumers_unproven() {
    let state = replay("2_unknown_view_replace.sql");
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    for name in ["review_replaced_a", "review_replaced_b"] {
        let view = state
            .relation("public", name)
            .unwrap()
            .view
            .as_ref()
            .unwrap();
        assert!(!view.dependencies_complete);
        assert!(view.dependencies.is_empty());
        assert!(catalog.view_query(name).is_none());
    }
    for name in ["review_consumer_a", "review_consumer_b"] {
        assert!(state.relation("public", name).is_some());
        assert!(catalog.view_query(name).is_none());
    }
    assert!(catalog.view_query("review_survives").is_some());
}

#[test]
fn casts_and_typed_literals_need_a_known_path_only_if_the_type_is_unqualified() {
    let state = replay("3_unknown_view_casts.sql");
    for name in ["review_unqualified_cast", "review_unqualified_literal"] {
        assert!(state.relation("public", name).is_none());
    }
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    for name in ["review_qualified_cast", "review_qualified_literal"] {
        assert!(catalog.view_query(name).is_some());
    }
}

#[test]
fn a_skipped_column_rename_withholds_the_partition_key() {
    let state = replay("4_unknown_partition_rename.sql");
    let source = state.relation("public", "review_partitioned").unwrap();
    assert!(!source.coverage.partitions.is_proven());
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    let source = catalog.table("review_partitioned").unwrap();
    assert!(source.partition_key.is_none());
}

#[test]
fn unicode_trigger_identifiers_and_postgres_numeric_argument_spelling_survive_projection() {
    let state = load_state(
        "ddl-policy-triggers",
        &["16_unicode_and_numeric_arguments.sql"],
    );
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    let trigger = &catalog.table("rémunération").unwrap().triggers[0];
    assert_eq!(trigger.name, "\"évolution\"");
    assert_eq!(trigger.update_columns, ["état"]);
    assert_eq!(
        trigger.arguments,
        ["42", "00042.0", "002147483648", "00042"]
    );
}

#[test]
fn relation_renames_withhold_old_expressions_and_only_stale_routine_definitions() {
    use no_mistakes_postgres_engine::CatalogCoverage;

    let dir = "review-oid-rename-index";
    let initial = load_state(dir, &["1_setup.sql"]);
    for name in ["explicit_relation_pointer", "implicit_relation_pointer"] {
        assert!(initial
            .relation("public", name)
            .unwrap()
            .coverage
            .columns
            .is_proven());
    }
    let renamed = load_state(dir, &["1_setup.sql", "2_rename.sql"]);
    let routine = renamed
        .functions
        .iter()
        .find(|(key, _)| key.name == "rename_body")
        .unwrap()
        .1;
    assert!(routine.has_proven_identity());
    assert!(!routine.has_proven_definition());
    for name in ["explicit_relation_pointer", "implicit_relation_pointer"] {
        assert!(!renamed
            .relation("public", name)
            .unwrap()
            .coverage
            .columns
            .is_proven());
    }
    assert!(renamed
        .relation("public", "text_relation_pointer")
        .unwrap()
        .coverage
        .columns
        .is_proven());
    let catalog = SchemaCatalog::from_schema_state(&renamed, Some("public")).unwrap();
    assert_eq!(catalog.coverage(), CatalogCoverage::Partial);
    assert_eq!(
        catalog
            .functions()
            .map(|function| function.name.as_str())
            .collect::<Vec<_>>(),
        ["runtime_body", "unaffected_body"],
    );

    let replaced = load_state(dir, &["1_setup.sql", "2_rename.sql", "3_replace.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&replaced, Some("public")).unwrap();
    assert!(catalog
        .functions()
        .any(|function| function.name == "rename_body"));
}

#[test]
fn dropping_tables_invalidates_defaults_on_owned_indexes_and_cascades_renamed_routines() {
    let state = load_state(
        "review-oid-rename-index",
        &["1_setup.sql", "2_rename.sql", "4_drop.sql"],
    );
    for name in [
        "index_reference",
        "key_index_reference",
        "explicit_relation_pointer",
    ] {
        assert!(
            !state
                .relation("public", name)
                .unwrap()
                .coverage
                .columns
                .is_proven(),
            "{name}"
        );
    }
    for name in ["text_relation_pointer", "index_text_reference"] {
        assert!(
            state
                .relation("public", name)
                .unwrap()
                .coverage
                .columns
                .is_proven(),
            "{name}"
        );
    }
    assert!(!state.functions.keys().any(|key| key.name == "rename_body"));
    assert!(state.functions.keys().any(|key| key.name == "runtime_body"));
}

#[test]
fn column_cascades_withhold_routines_bound_to_potentially_removed_columns() {
    let initial = load_state("review-routine-column-cascade", &["1_setup.sql"]);
    let before = SchemaCatalog::from_schema_state(&initial, Some("public")).unwrap();
    assert_eq!(before.functions().count(), 5);
    assert!(before.view_query("routine_column_dependent_view").is_some());

    let state = load_state(
        "review-routine-column-cascade",
        &["1_setup.sql", "2_drop.sql"],
    );
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    for name in [
        "read_removed_column",
        "read_surviving_column",
        "read_removed_indirectly",
    ] {
        let routine = state
            .functions
            .iter()
            .find(|(key, _)| key.name == name)
            .unwrap()
            .1;
        assert!(!routine.has_proven_identity(), "{name}");
        assert!(catalog.functions().all(|function| function.name != name));
    }
    let mut remaining = catalog
        .functions()
        .map(|function| function.name.as_str())
        .collect::<Vec<_>>();
    remaining.sort_unstable();
    assert_eq!(remaining, ["read_at_runtime", "read_unrelated_column"]);
    assert!(catalog
        .view_query("routine_column_dependent_view")
        .is_none());
}

#[test]
fn schema_moves_withhold_old_routines_and_report_uncertainty_in_the_destination() {
    use no_mistakes_postgres_engine::CatalogCoverage;

    let state = load_state(
        "review-routine-schema-moves",
        &["1_setup.sql", "2_move.sql"],
    );
    let routine = |schema: &str, name: &str, signature: &[&str]| {
        state
            .functions
            .iter()
            .find(|(key, _)| {
                key.schema == schema && key.name == name && key.argument_types == signature
            })
            .map(|(_, function)| function)
    };
    assert!(routine("public", "moved_to_schema", &[]).is_none());
    assert!(!routine("moved_routines", "moved_to_schema", &[])
        .unwrap()
        .has_proven_identity());
    for schema in ["public", "moved_routines"] {
        assert!(!routine(schema, "maybe_moved_to_schema", &["integer"])
            .unwrap()
            .has_proven_identity());
    }
    let old = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    assert_eq!(
        old.functions()
            .map(|function| function.name.as_str())
            .collect::<Vec<_>>(),
        ["source_schema_control"]
    );
    assert!(old.view_query("references_moved_function").is_none());
    let destination = SchemaCatalog::from_schema_state(&state, Some("moved_routines")).unwrap();
    assert_eq!(destination.coverage(), CatalogCoverage::Partial);
    assert_eq!(
        destination
            .functions()
            .map(|function| function.name.as_str())
            .collect::<Vec<_>>(),
        ["destination_schema_control"]
    );
}

#[test]
fn uncertain_enums_mark_selected_catalog_partial() {
    use no_mistakes_postgres_engine::CatalogCoverage;

    let state = load_state("edge-cases", &["uncertain_enum_coverage.sql"]);
    assert!(state.opaque_statements.is_empty());
    let public = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    assert_eq!(public.coverage(), CatalogCoverage::Partial);
    assert!(public.enum_type("status").is_none());

    let enum_review = SchemaCatalog::from_schema_state(&state, Some("enum_review")).unwrap();
    assert_eq!(enum_review.coverage(), CatalogCoverage::Complete);
    assert!(enum_review.enum_type("status").is_some());

    let all = SchemaCatalog::from_schema_state(&state, None).unwrap();
    assert_eq!(all.coverage(), CatalogCoverage::Partial);
}

#[test]
fn conditional_discard_temp_preserves_permanent_relation_coverage() {
    use no_mistakes_postgres_engine::CatalogCoverage;

    let state = load_state("edge-cases", &["review_conditional_discard_temp.sql"]);
    let items = state.relation("public", "items").unwrap();
    assert!(items.coverage.all_proven());
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    assert_eq!(catalog.coverage(), CatalogCoverage::Complete);
    let shadow = load_state(
        "edge-cases",
        &["review_conditional_discard_temp_shadow.sql"],
    );
    assert!(!shadow
        .relation("public", "items")
        .unwrap()
        .coverage
        .columns
        .is_proven());
    assert!(shadow
        .relation("public", "untouched")
        .unwrap()
        .coverage
        .all_proven());
    assert_eq!(
        SchemaCatalog::from_schema_state(&shadow, Some("public"))
            .unwrap()
            .coverage(),
        CatalogCoverage::Partial
    );
}

#[test]
fn conditional_discard_temp_view_coverage_respects_temp_targets_and_search_path() {
    use no_mistakes_postgres_engine::CatalogCoverage;

    let state = load_state("edge-cases", &["review_conditional_discard_temp_views.sql"]);
    assert!(state.opaque_statements.is_empty());
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    assert_eq!(catalog.coverage(), CatalogCoverage::Complete);
    assert!(catalog.view_query("item_ids").is_some());

    let shadow = load_state(
        "edge-cases",
        &["review_conditional_discard_temp_view_shadow.sql"],
    );
    assert!(!shadow.opaque_statements.is_empty());
    assert_eq!(
        SchemaCatalog::from_schema_state(&shadow, Some("public"))
            .unwrap()
            .coverage(),
        CatalogCoverage::Partial
    );
}

#[test]
fn conditional_discard_temp_guarded_add_column_keeps_proven_noop_columns() {
    use no_mistakes_postgres_engine::CatalogCoverage;

    let state = load_state(
        "edge-cases",
        &["review_conditional_discard_temp_noop_add_column.sql"],
    );
    assert!(state.opaque_statements.is_empty());
    assert!(state
        .relation("public", "items")
        .unwrap()
        .coverage
        .all_proven());
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    assert_eq!(catalog.coverage(), CatalogCoverage::Complete);
    assert!(catalog
        .relation("items")
        .unwrap()
        .columns
        .iter()
        .any(|c| c.name == "id"));

    let added = load_state(
        "edge-cases",
        &["review_conditional_discard_temp_guarded_add_new.sql"],
    );
    assert!(!added
        .relation("public", "items")
        .unwrap()
        .coverage
        .columns
        .is_proven());
    assert_eq!(
        SchemaCatalog::from_schema_state(&added, Some("public"))
            .unwrap()
            .coverage(),
        CatalogCoverage::Partial
    );
}

#[test]
fn out_of_scope_conditional_cascade_keeps_a_dependent_view_catalog_partial() {
    use no_mistakes_postgres_engine::CatalogCoverage;

    let state = replay("out_of_scope_cascade_view.sql");
    let public = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    assert_eq!(public.coverage(), CatalogCoverage::Partial);
}

#[test]
fn out_of_scope_index_gap_keeps_a_view_catalog_complete() {
    use no_mistakes_postgres_engine::CatalogCoverage;

    let state = replay("out_of_scope_conditional_index_view.sql");
    let public = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    assert_eq!(public.coverage(), CatalogCoverage::Complete);
}
