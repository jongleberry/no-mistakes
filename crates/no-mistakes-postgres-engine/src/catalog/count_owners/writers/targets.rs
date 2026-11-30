use super::WriterCounts;
use crate::catalog::{names::split_name, CatalogTriggerWrite, SchemaCatalog};

pub(super) fn record(
    catalog: &SchemaCatalog,
    counts: &mut WriterCounts,
    write: &CatalogTriggerWrite,
) -> bool {
    let (schema, bare) = split_name(&write.relation);
    if schema.is_some() {
        if let Some(target) = catalog.relation(&write.relation) {
            counts.record(&target.name, write);
        }
        return catalog.view_relation(&write.relation).is_none();
    }
    for target in catalog.tables() {
        if split_name(&target.name).1 == bare {
            counts.record(&target.name, write);
        }
    }
    !catalog.views().any(|view| split_name(&view.name).1 == bare)
}

#[cfg(test)]
mod tests {
    use super::{record, WriterCounts};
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
}
