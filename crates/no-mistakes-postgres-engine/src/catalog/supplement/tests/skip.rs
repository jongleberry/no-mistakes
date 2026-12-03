use super::{fixture_root, CatalogTreatment, SchemaState};
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn skip_column_drift_retains_independent_columns_and_keys() {
    let root = fixture_root();
    let load = |name: &str| {
        let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
        SchemaState::from_named_files(&[(name, &facts)])
    };
    let migration = load("column-skip-migration.sql");
    let snapshot = crate::catalog::from_state::snapshot_from_state(
        &load("column-skip-database.sql"),
        Some("public"),
    );
    let result = super::super::merge::merge(
        &migration,
        Some("public"),
        "column-skip-database.sql".to_string(),
        snapshot,
        Default::default(),
    )
    .unwrap();
    assert_eq!(result.conflicts.len(), 1);
    let skip = result.project(CatalogTreatment::Skip).unwrap();
    assert_eq!(skip.coverage(), crate::CatalogCoverage::Partial);
    let table = skip.table("entries").unwrap();
    assert_eq!(table.columns.len(), 1);
    assert_eq!(table.columns[0].name, "email");
    assert!(table.primary_key.is_none());
    assert_eq!(table.indexes.len(), 1);
    assert_eq!(table.indexes[0].name, "entries_email_key");
    let links = skip.table("entry_links").unwrap();
    assert_eq!(links.primary_key.as_deref(), Some(["id".into()].as_slice()));
    assert_eq!(links.foreign_keys.len(), 1);
    assert_eq!(links.foreign_keys[0].name, "entry_links_entry_email_fkey");
}
