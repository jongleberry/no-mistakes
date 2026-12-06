use super::{load_state, SchemaCatalog};

#[test]
fn view_catalog_uses_declared_output_aliases_and_withholds_stale_definitions() {
    let state = load_state("ddl-view-shape", &["views.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    for view in ["aliased_view", "sorted_alias_view"] {
        assert_eq!(
            catalog.view_column_layout(view).as_deref().unwrap(),
            [String::from("ExternalId"), String::from("label")]
        );
    }
    assert_eq!(
        catalog
            .view_column_layout("expression_alias_view")
            .as_deref()
            .unwrap(),
        [String::from("value")]
    );
    assert_eq!(
        catalog
            .try_view_query("sorted_alias_view")
            .unwrap()
            .to_string(),
        "SELECT id AS \"ExternalId\", label FROM public.alias_source ORDER BY 1"
    );
    for view in ["affected_view", "complex_view"] {
        assert!(state.relation("public", view).is_some(), "{view}");
        assert!(catalog.view_query(view).is_none(), "{view}");
    }
    assert_eq!(
        catalog
            .view_column_layout("unaffected_view")
            .as_deref()
            .unwrap(),
        [String::from("label")]
    );
}

#[test]
fn replayed_view_queries_use_creation_bindings() {
    let state = load_state("ddl-view-bindings", &["1_creation_bindings.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    let query = catalog.try_view_query("record_view").unwrap();
    assert_eq!(query.to_string(), "SELECT id FROM archive.records");
    let id = [String::from("id")];
    assert!(catalog.columns_pin_one_row("records", &id));
    assert!(!catalog.columns_pin_one_row("archive.records", &id));

    let cte = catalog.try_view_query("cte_view").unwrap();
    assert_eq!(
        cte.to_string(),
        "WITH local_records AS (SELECT id FROM archive.records) SELECT id FROM local_records"
    );
    assert!(state.relation("public", "shadowed_view").is_some());
    assert!(catalog.view_query("shadowed_view").is_none());
    assert_eq!(
        catalog
            .try_view_query("unqualified_table_view")
            .unwrap()
            .to_string(),
        "SELECT id FROM archive.records"
    );
    assert_eq!(
        catalog
            .try_view_query("qualified_table_view")
            .unwrap()
            .to_string(),
        "SELECT id FROM archive.records"
    );
}

#[test]
fn view_headers_preserve_top_level_order_and_withhold_shadowed_input_names() {
    let state = load_state("ddl-view-binding-review", &["1_ordering_aliases.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    let query = catalog.try_view_query("order_output_renamed").unwrap();
    assert_eq!(
        query.to_string(),
        "SELECT id AS customer, label AS priority FROM public.sort_source ORDER BY 2 ASC NULLS LAST, 1 DESC LIMIT 2"
    );
    assert_eq!(
        catalog
            .view_column_layout("order_output_renamed")
            .as_deref()
            .unwrap(),
        ["customer", "priority"]
    );
    assert_eq!(
        catalog
            .try_view_query("order_input_unchanged")
            .unwrap()
            .to_string(),
        "SELECT label AS customer FROM public.sort_source ORDER BY id"
    );
    for name in ["order_input_shadowed", "order_grouped"] {
        assert!(state.relation("public", name).is_some());
        assert!(catalog.view_query(name).is_none());
    }
}

#[test]
fn builtin_display_spellings_keep_qualified_columns_replayable_at_unknown_paths() {
    let state = load_state(
        "ddl-view-binding-review",
        &["2_builtin_types_under_unknown_path.sql"],
    );
    let table = state.relation("public", "known_builtins").unwrap();
    assert!(table.coverage.columns.is_proven());
    assert_eq!(
        table
            .columns
            .iter()
            .map(|column| column.data_type.as_str())
            .collect::<Vec<_>>(),
        [
            "numeric(10,2)",
            "timestamp without time zone",
            "timestamp(3) without time zone",
            "time(2) without time zone",
            "character varying(12)[]",
            "bit(8)",
        ]
    );
    let table = state.relation("public", "known_table").unwrap();
    assert!(table.coverage.columns.is_proven());
    assert_eq!(table.columns[1].data_type, "timestamp(2) without time zone");

    let state = load_state(
        "ddl-view-binding-review",
        &["3_custom_types_under_unknown_path.sql"],
    );
    for name in [
        "unresolved_custom",
        "unresolved_quoted_custom",
        "unresolved_temporal_alias",
        "unresolved_bit_alias",
        "unresolved_quoted_timestamp",
    ] {
        assert!(state.relation("public", name).is_none());
    }
}
