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
mod tests;
