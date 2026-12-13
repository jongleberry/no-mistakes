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
