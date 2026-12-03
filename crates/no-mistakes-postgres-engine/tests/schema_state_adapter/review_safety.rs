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
