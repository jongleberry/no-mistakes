use super::super::super::CatalogTreatment;
use super::load;
use no_mistakes_postgres_sql::SchemaCoverageCategory as Category;

#[test]
fn matching_view_enum_types_agree_in_scoped_and_unscoped_catalogs() {
    let directory = super::fixture_root();
    let migration = "view-enum-types.sql";
    let facts = super::extract_migration_facts(
        &std::fs::read_to_string(directory.join(migration)).unwrap(),
    );
    let state = super::SchemaState::from_named_files(&[(migration, &facts)]);
    for schema in [Some("public"), None] {
        let supplement = crate::catalog::supplement::supplement_from_file(
            &state,
            schema,
            &directory,
            "view-enum-types.json",
            &super::FsSources,
        )
        .unwrap();
        assert!(
            supplement.conflicts.is_empty(),
            "{:?}",
            supplement.conflicts
        );
        let projected = supplement.project(CatalogTreatment::Sql).unwrap();
        let view = projected.view_relation("public.widget_states").unwrap();
        let columns = view.columns.as_ref().unwrap();
        assert_eq!(columns["number"].data_type, "bigint");
        assert_eq!(
            columns["magnitude"].data_type,
            schema.map_or("public.\"bigint\"", |_| "\"bigint\"")
        );
        let shape = crate::catalog::supplement::migration_shape_projection(
            &state,
            schema,
            Some(&supplement),
        )
        .unwrap();
        let grouped = shape.view_relation("public.grouped_widgets").unwrap();
        assert!(!grouped.definition.is_empty());
        assert_eq!(
            grouped.columns.as_ref().unwrap()["widget_id"].data_type,
            "integer"
        );
        let no_reads = shape.view_relation("public.no_table_reads").unwrap();
        assert!(no_reads.definition.is_empty());
    }
}

#[test]
fn replayed_filtered_count_agrees_with_the_database_definition() {
    let result = load("filtered-count.sql", "filtered-count.json");
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    let view = sql.view_relation("widget_totals").unwrap();
    assert_eq!(view.columns.as_ref().unwrap()["total"].data_type, "bigint");
}

#[test]
fn ordered_view_reconciliation_compares_deparsed_sort_keys() {
    let result = load("ordered-view-rename.sql", "ordered-view-rename.json");
    let conflicts: Vec<_> = result
        .conflicts
        .iter()
        .map(|conflict| (conflict.object.as_str(), conflict.field))
        .collect();
    assert_eq!(
        conflicts,
        [
            ("view:public.alias_order", "definition"),
            ("view:public.random_order", "definition"),
            ("view:public.random_order_expression", "definition"),
        ]
    );
}

#[test]
fn matching_view_definitions_keep_proven_types_and_report_catalog_drift() {
    let result = load("view-column-drift.sql", "view-column-drift.json");
    let conflict = result
        .conflicts
        .iter()
        .find(|conflict| conflict.object == "view:public.widget_ids")
        .unwrap();
    assert_eq!(conflict.field, "columns");
    assert_eq!(conflict.category, Some(Category::Columns));

    for (mode, data_type) in [
        (CatalogTreatment::Sql, "uuid"),
        (CatalogTreatment::Database, "text"),
    ] {
        let catalog = result.project(mode).unwrap();
        let view = catalog.view_relation("widget_ids").unwrap();
        assert_eq!(view.columns.as_ref().unwrap()["id"].data_type, data_type);
    }
}

#[test]
fn projectable_view_definition_conflict_rejects_stale_column_evidence() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    let conflict = result
        .conflicts
        .iter()
        .find(|conflict| conflict.object == "view:public.reshaped_account_ids")
        .unwrap();
    assert_eq!(conflict.field, "definition");
    assert_eq!(
        conflict.migration_value,
        "SELECT id FROM public.accounts WHERE id > 0"
    );
    assert_eq!(
        conflict.catalog_value,
        "SELECT id AS id FROM public.accounts"
    );

    let sql = result.project(CatalogTreatment::Sql).unwrap();
    let view = sql.view_relation("reshaped_account_ids").unwrap();
    assert_eq!(
        view.definition,
        "SELECT id FROM public.accounts WHERE id > 0"
    );
    assert_eq!(view.columns.as_ref().unwrap()["id"].data_type, "integer");

    let database = result.project(CatalogTreatment::Database).unwrap();
    let view = database.view_relation("reshaped_account_ids").unwrap();
    assert_eq!(view.definition, "SELECT id AS id FROM public.accounts");
    assert_eq!(view.columns.as_ref().unwrap()["id"].data_type, "text");
}

#[test]
fn shadowed_cte_view_definition_conflict_rejects_column_evidence() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    let conflict = result
        .conflicts
        .iter()
        .find(|conflict| conflict.object == "view:public.shadowed_account_ids")
        .unwrap();
    assert_eq!(conflict.field, "definition");
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    let view = sql.view_relation("shadowed_account_ids").unwrap();
    assert_eq!(view.columns.as_ref().unwrap()["id"].data_type, "integer");
}

include!("definitions/relation_bindings.rs");

#[test]
fn view_columns_reconcile_types_within_the_authored_search_path() {
    let result = load(
        "view-column-type-uncertainty.sql",
        "view-column-type-uncertainty.json",
    );
    let catalog = result.project(CatalogTreatment::Sql).unwrap();
    let columns = catalog
        .view_relation("public.job_cache")
        .unwrap()
        .columns
        .as_ref()
        .unwrap();
    assert_eq!(columns["status"].data_type, "audit.job_status");
    assert_eq!(columns["external_id"].data_type, "audit.external_id");
    assert!(result.conflicts.iter().any(|conflict| {
        conflict.relation == "public.stale_job_cache" && conflict.field == "columns"
    }));
}

#[test]
fn query_scopes_preserve_sort_binding() {
    let result = load("query-scopes.sql", "query-scopes.json");
    let conflicts: Vec<_> = result
        .conflicts
        .iter()
        .map(|conflict| (conflict.object.as_str(), conflict.field))
        .collect();
    assert_eq!(
        conflicts,
        [
            ("view:public.redirected", "definition"),
            ("view:public.repeated", "definition")
        ]
    );
}

#[test]
fn generated_view_column_typmods_match_cross_schema_projection() {
    let result = load("view-typmods.sql", "view-typmods.json");
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
}

#[test]
fn generated_view_column_typmods_still_detect_drift() {
    let dir = super::fixture_root();
    let sql = "view-typmods.sql";
    let facts = super::extract_migration_facts(&std::fs::read_to_string(dir.join(sql)).unwrap());
    let state = super::SchemaState::from_named_files(&[(sql, &facts)]);
    let catalog: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("view-typmods.json")).unwrap()).unwrap();
    for (column, changed) in [
        ("code", "character"),
        ("fixed", "character(4)"),
        ("title", "character varying(6)"),
        ("price", "numeric(9,3)"),
        ("tags", "character varying(8)"),
        ("codes", "character(1)[]"),
        ("category", "other.label"),
        ("title", "archive.varchar(5)"),
        ("title", "pg_catalog.varchar(5) trailing"),
    ] {
        let mut observed = catalog.clone();
        observed["views"]["entry_summary"]["columns"][column]["dataType"] = changed.into();
        let result =
            crate::catalog::supplement::supplement_from_value(&state, Some("public"), observed)
                .unwrap();
        assert!(
            result
                .conflicts
                .iter()
                .any(|conflict| conflict.object == "view:public.entry_summary"
                    && conflict.field == "columns"),
            "{column} changed to {changed}"
        );
    }
}
