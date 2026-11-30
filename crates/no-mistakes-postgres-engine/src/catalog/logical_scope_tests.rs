use super::SchemaCatalog;
use std::path::PathBuf;

fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/postgres/catalog-logical-scope")
}

#[test]
fn logical_tables_keep_nested_parents_without_hiding_public_leaf_facts() {
    let json = std::fs::read_to_string(fixture_root().join("with-local-leaf/schema.json")).unwrap();
    let catalog = SchemaCatalog::from_json(&json).unwrap();
    assert!(catalog.tables().any(|table| table.name == "BadLeaf"));
    let logical = catalog
        .logical_tables()
        .map(|table| table.name.as_str())
        .collect::<Vec<_>>();
    assert!(!logical.contains(&"BadLeaf"));
    assert!(logical.contains(&"accounts"));
    assert!(logical.contains(&"parent_accounts"));
    assert!(logical.contains(&"nested_events_2026"));
}
