use super::{load_state, SchemaCatalog};

#[test]
fn views_freeze_supported_wildcards_before_source_columns_change() {
    let state = load_state("ddl-view-shape", &["wildcard_freeze.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    for (view, expected) in [
        ("wildcard_original", ["zeta", "alpha", "Mixed Case"]),
        ("wildcard_table", ["zeta", "alpha", "Mixed Case"]),
        ("wildcard_materialized", ["zeta", "alpha", "Mixed Case"]),
        (
            "wildcard_aliased",
            ["External Zeta", "External Alpha", "Mixed Case"],
        ),
    ] {
        assert_eq!(
            catalog.view_column_layout(view).as_deref().unwrap(),
            expected
        );
    }
    for view in ["wildcard_joined", "wildcard_positional_aliases"] {
        assert!(state.relation("public", view).is_some());
        assert!(catalog.view_query(view).is_none());
    }
    assert!(catalog
        .try_view_query("wildcard_count")
        .unwrap()
        .to_string()
        .contains("pg_catalog.count(*)"));
}
