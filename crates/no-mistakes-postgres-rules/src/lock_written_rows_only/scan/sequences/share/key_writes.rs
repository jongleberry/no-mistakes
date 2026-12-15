use super::super::super::statements::CatalogInvalidations;
use super::super::unique::CatalogContext;
use no_mistakes_postgres_engine::statements::lock_writes::{LockWriteFacts, ShareStatement};
use no_mistakes_postgres_engine::EmbeddedSqlCall;
use std::collections::BTreeSet;

pub(super) struct KeyWrites<'a, 'facts> {
    pub(super) catalog: CatalogContext<'a, 'facts>,
    pub(super) unresolved: &'a BTreeSet<u32>,
}

impl KeyWrites<'_, '_> {
    pub(super) fn matches(
        &self,
        call: &EmbeddedSqlCall,
        access: &LockWriteFacts,
        statement: &ShareStatement,
        index: usize,
    ) -> bool {
        if statement.deletes.binary_search(&index).is_ok() {
            return true;
        }
        let (Some(relation), Some(columns)) = (
            access.writes[index].relation.as_deref(),
            statement.update_columns.get(&index),
        ) else {
            return false;
        };
        CatalogInvalidations::for_lock(self.catalog, call, Some(relation), self.unresolved)
            .is_some_and(|catalog| {
                catalog
                    .unique_keys_for_lock(relation, true)
                    .iter()
                    .flatten()
                    .any(|column| columns.contains(column))
                    || catalog.relation(relation).is_some_and(|table| {
                        table.indexes.iter().any(|index| {
                            index.unique
                                && index.valid
                                && index.ready
                                && index.live
                                && index.immediate
                                && index.predicate.is_none()
                                && index.keys.iter().all(|key| key.column.is_some())
                                && index.keys.iter().any(|key| {
                                    key.column
                                        .as_ref()
                                        .is_some_and(|column| columns.contains(column))
                                })
                        })
                    })
            })
    }
}
