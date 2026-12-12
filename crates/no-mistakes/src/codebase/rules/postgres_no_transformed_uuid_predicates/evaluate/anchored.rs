use super::{Columns, IndexEvidence};
use crate::codebase::postgres::statements::SqlTransformedColumnUseFact;

impl Columns<'_> {
    pub(super) fn anchor_index(&self, use_: &SqlTransformedColumnUseFact) -> IndexEvidence {
        let mut evidence = IndexEvidence::Absent;
        for anchor in &use_.bare_anchors {
            let Ok(owner) = self.resolve_owner(
                &anchor.table,
                &anchor.column,
                anchor.candidate_tables.as_deref(),
            ) else {
                continue;
            };
            if owner.runtime {
                evidence = IndexEvidence::UnknownRuntimeInventory;
                continue;
            }
            let Some(table) = self.catalog.bounded_relation(owner.table) else {
                continue;
            };
            let leading = |columns: &[String]| columns.first() == Some(&anchor.column);
            if table.indexes.iter().any(|index| {
                ((index.valid && index.ready && index.live)
                    || (index.static_uniqueness && index.immediate))
                    && index.predicate.is_none()
                    && index.access_method.eq_ignore_ascii_case("btree")
                    && index.keys.first().is_some_and(|key| {
                        key.ordering_supported && key.column.as_ref() == Some(&anchor.column)
                    })
            }) || (table.primary_key.as_deref().is_some_and(leading)
                && !table.indexes.iter().any(|index| index.primary))
                || table.unique_constraints.iter().any(|key| {
                    leading(&key.columns)
                        && !table.indexes.iter().any(|index| {
                            index.constraint_backed
                                && index
                                    .keys
                                    .iter()
                                    .map(|part| part.column.as_deref())
                                    .eq(key.columns.iter().map(|column| Some(column.as_str())))
                        })
                })
            {
                return IndexEvidence::Usable;
            }
        }
        evidence
    }
}
