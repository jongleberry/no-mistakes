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

impl super::SchemaState {
    // With no database proof, every qualified drop is potentially global. Its
    // order still has to follow creation of the schema or a possible source.
    pub(super) fn unscoped_routine_start(&self, schema: &str) -> usize {
        let start = self
            .routine_schema_start
            .get(schema)
            .copied()
            .unwrap_or_default();
        self.routine_import_start
            .get(schema)
            .map_or(start, |source| start.min(*source))
    }

    pub(super) fn inherit_routine_start(&mut self, destination: &str, start: usize) {
        if start < self.unscoped_routine_start(destination) {
            self.routine_import_start
                .insert(destination.to_owned(), start);
        }
    }
}
