use super::super::super::supplement_from_file;
use super::catalog_fixture_root;
use crate::test_support::FsSources;
use crate::SchemaState;
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaCoverageCategory as Category};

#[test]
fn cte_body_column_qualifier_difference_reconciles_columns() {
    let dir = catalog_fixture_root();
    let sql = "cte-view-qualifiers.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(dir.join(sql)).unwrap());
    let state = SchemaState::from_named_files(&[(sql, &facts)]);
    let result = supplement_from_file(
        &state,
        Some("public"),
        &dir,
        "cte-view-qualifiers.json",
        &FsSources,
    )
    .unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
    assert!(result
        .resolved
        .get(&("public".into(), "cte_job_ids".into()))
        .unwrap()
        .contains(&Category::Columns));
}

#[test]
fn nested_view_order_preserves_catalog_column_evidence() {
    let dir = catalog_fixture_root().join("nested-view-order");
    let sql = "01-views.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(dir.join(sql)).unwrap());
    let state = SchemaState::from_named_files(&[(sql, &facts)]);
    let result =
        supplement_from_file(&state, Some("public"), &dir, "catalog.json", &FsSources).unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
    for name in ["ranked", "first_score"] {
        assert!(
            result.resolved[&("public".into(), name.into())].contains(&Category::Columns),
            "{name}"
        );
    }
}
