use super::super::super::CatalogTreatment;
use super::load;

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

#[test]
fn view_catalog_aliases_preserve_unmodified_column_identity() {
    let dir = super::fixture_root();
    let sql = "view-catalog-aliases.sql";
    let facts = super::extract_migration_facts(&std::fs::read_to_string(dir.join(sql)).unwrap());
    let state = super::SchemaState::from_named_files(&[(sql, &facts)]);
    let catalog: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("view-catalog-aliases.json")).unwrap())
            .unwrap();
    for schema in [Some("public"), None] {
        let compare = |input| {
            crate::catalog::supplement::supplement_from_value(&state, schema, input)
                .unwrap()
                .conflicts
        };
        let matching = compare(catalog.clone());
        assert!(matching.is_empty(), "{matching:?}");
        for view in ["label_types", "label_snapshot"] {
            for (column, old_spelling) in [
                ("code", "character"),
                ("codes", "character[]"),
                ("flags", "bit"),
                ("masks", "bit[]"),
            ] {
                let mut observed = catalog.clone();
                observed["views"][view]["columns"][column]["dataType"] = old_spelling.into();
                let conflicts = compare(observed);
                assert_eq!(conflicts.len(), 1, "{view}.{column}: {conflicts:?}");
                assert_eq!(conflicts[0].field, "columns");
            }
        }
    }
}

#[test]
fn projected_columns_share_the_original_type_lookup() {
    let result = load("view-bindings/bindings.sql", "view-bindings/bindings.json");
    let mut views: Vec<_> = result
        .conflicts
        .iter()
        .map(|conflict| {
            assert_eq!(conflict.field, "columns");
            conflict.relation.as_str()
        })
        .collect();
    views.sort_unstable();
    assert_eq!(views, ["public.aliased", "public.direct", "public.nested"]);
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    let skip = result.project(CatalogTreatment::Skip).unwrap();
    for name in views {
        let columns = sql.view_relation(name).unwrap().columns.as_ref().unwrap();
        assert!(columns
            .values()
            .all(|column| column.data_type == "job_status"));
        assert!(skip
            .view_relation(name)
            .is_none_or(|view| view.columns.is_none()));
    }
    assert!(skip
        .view_relation("public.matching")
        .unwrap()
        .columns
        .is_some());
}

#[test]
fn projected_temporal_precision_matches_the_generated_catalog() {
    let result = load("view-bindings/temporal.sql", "view-bindings/temporal.json");
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
}

#[test]
fn lower_temporal_precision_is_distinct() {
    let root = super::fixture_root().join("view-bindings");
    let facts = super::extract_migration_facts(
        &std::fs::read_to_string(root.join("temporal.sql")).unwrap(),
    );
    let state = super::SchemaState::from_named_files(&[("temporal.sql", &facts)]);
    let mut observed: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join("temporal.json")).unwrap()).unwrap();
    observed["views"]["event_times"]["columns"]["precise"]["dataType"] =
        "time(4) without time zone".into();
    let result =
        crate::catalog::supplement::supplement_from_value(&state, Some("public"), observed)
            .unwrap();
    assert_eq!(result.conflicts.len(), 1);
    assert_eq!(result.conflicts[0].field, "columns");
}
