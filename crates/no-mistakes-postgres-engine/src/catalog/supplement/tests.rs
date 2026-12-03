use super::{supplement_columns_from_file, ColumnConflict};
use crate::test_support::FsSources;
use crate::{SchemaCatalog, SchemaProvenance, SchemaState};
use no_mistakes_postgres_sql::extract_migration_facts;
use std::path::PathBuf;

fn fixture() -> (PathBuf, SchemaState) {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/postgres/schema-supplement");
    let name = "01_accounts.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    (root, SchemaState::from_named_files(&[(name, &facts)]))
}

#[test]
fn fills_unknown_columns_and_reports_proven_conflicts() {
    let (root, state) = fixture();
    let baseline = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    let result =
        supplement_columns_from_file(&state, Some("public"), &root, "catalog.json", &FsSources)
            .unwrap();
    assert!(result.warning.is_none());
    let baseline_archive = &baseline.table("account_archive").unwrap().columns;
    let filled_archive = &result.catalog.table("account_archive").unwrap().columns;
    assert!(baseline_archive.is_empty());
    assert_eq!(
        filled_archive
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>(),
        ["id", "email"]
    );
    assert_eq!(
        baseline.table("accounts").unwrap(),
        result.catalog.table("accounts").unwrap()
    );
    assert_eq!(
        result.conflicts,
        [ColumnConflict {
            object: "public.accounts.id".into(),
            migration: SchemaProvenance::new("01_accounts.sql", 2),
            field: "dataType",
            migration_value: serde_json::json!("bigint"),
            catalog_value: serde_json::json!("integer"),
        }]
    );
    println!("Before supplement: account_archive columns = {baseline_archive:?}");
    println!(
        "After supplement: account_archive columns = {:?}",
        filled_archive
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>()
    );
    let conflict = &result.conflicts[0];
    println!(
        "Conflict: {}.{} at {}:{} (migration {}, catalog {})",
        conflict.object,
        conflict.field,
        conflict.migration.file,
        conflict.migration.line,
        conflict.migration_value,
        conflict.catalog_value
    );
}

#[test]
fn old_catalog_warns_and_keeps_static_facts() {
    let (root, state) = fixture();
    let result = supplement_columns_from_file(
        &state,
        Some("public"),
        &root,
        "old-catalog.json",
        &FsSources,
    )
    .unwrap();
    assert!(result.warning.unwrap().contains("formatVersion 2"));
    assert!(result.conflicts.is_empty());
    assert_eq!(
        result.catalog.table("accounts").unwrap().columns[0].data_type,
        "bigint"
    );
    assert!(result
        .catalog
        .table("account_archive")
        .unwrap()
        .columns
        .is_empty());
}
