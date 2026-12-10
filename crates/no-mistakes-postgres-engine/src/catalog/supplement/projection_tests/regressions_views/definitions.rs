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
        assert!(!no_reads.definition.is_empty());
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

#[test]
fn pg_prefixed_application_table_reconciles_but_a_system_namesake_conflicts() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    assert!(!result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.pg_job_ids" && conflict.field == "definition"
    }));
    assert!(result
        .resolved
        .get(&("public".into(), "pg_job_ids".into()))
        .unwrap()
        .contains(&Category::Columns));

    let conflict = result
        .conflicts
        .iter()
        .find(|conflict| conflict.object == "view:public.system_shadow_ids")
        .unwrap();
    assert_eq!(conflict.field, "definition");
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    let view = sql.view_relation("system_shadow_ids").unwrap();
    assert_eq!(view.columns.as_ref().unwrap()["id"].data_type, "integer");
}

#[test]
fn nonrecursive_cte_definition_qualification_difference_reconciles_columns() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    assert!(!result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.cte_body_account_ids" && conflict.field == "definition"
    }));
    assert!(result
        .resolved
        .get(&("public".into(), "cte_body_account_ids".into()))
        .unwrap()
        .contains(&Category::Columns));
}

#[test]
fn recursive_cte_definition_qualification_difference_stays_a_conflict() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    let conflict = result
        .conflicts
        .iter()
        .find(|conflict| conflict.object == "view:public.recursive_shadowed_account_ids")
        .unwrap();
    assert_eq!(conflict.field, "definition");
    assert!(result
        .project(CatalogTreatment::Sql)
        .unwrap()
        .view_relation("recursive_shadowed_account_ids")
        .unwrap()
        .columns
        .is_none());
}

#[test]
fn redundant_output_alias_and_quotes_reconcile_column_evidence() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    assert!(!result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.redundant_alias_account_ids"
            && conflict.field == "definition"
    }));
    assert!(result
        .resolved
        .get(&("public".into(), "redundant_alias_account_ids".into()))
        .unwrap()
        .contains(&Category::Columns));
}
