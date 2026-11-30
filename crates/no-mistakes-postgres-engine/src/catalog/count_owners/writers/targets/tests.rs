use super::record;
use crate::catalog::count_owners::writers::WriterCounts;
use crate::catalog::{CatalogTriggerWrite, SchemaCatalog, TriggerEvent};

#[test]
fn qualified_and_bare_partition_leaf_writes_share_one_counter() {
    let catalog = SchemaCatalog::from_json(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/catalog-logical-scope/with-local-leaf/schema.json"
    )))
    .unwrap();
    let leaf = catalog.relation("badleaf").unwrap();
    assert!(leaf.partition_of.is_some());
    let mut counts = WriterCounts {
        exact: Default::default(),
        entire_table: Default::default(),
    };
    let mut write = CatalogTriggerWrite {
        relation: "catalog_demo.badleaf".into(),
        event: TriggerEvent::Update,
        columns: vec!["email".into()],
    };
    assert!(record(&catalog, &mut counts, &write));
    assert!(counts.has_one(&leaf.name, "email"));
    write.relation = "badleaf".into();
    assert!(record(&catalog, &mut counts, &write));
    assert!(!counts.has_one(&leaf.name, "email"));
}
