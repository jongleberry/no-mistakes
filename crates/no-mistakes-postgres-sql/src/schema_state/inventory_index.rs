use std::collections::{BTreeMap, BTreeSet};
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct InventoryGapIndex {
    pub(super) global: Vec<(usize, usize)>,
    pub(super) by_schema: BTreeMap<String, Vec<(usize, usize)>>,
}

impl InventoryGapIndex {
    pub(super) fn insert(
        &mut self,
        order: usize,
        index: usize,
        schemas: Option<&BTreeSet<String>>,
    ) {
        if let Some(schemas) = schemas {
            for schema in schemas {
                self.by_schema
                    .entry(schema.clone())
                    .or_default()
                    .push((order, index));
            }
        } else {
            self.global.push((order, index));
        }
    }
}
