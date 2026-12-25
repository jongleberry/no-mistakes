//! Resolve bare pin candidates only when complete relation evidence identifies a single visible owner.
use no_mistakes_postgres_engine::statements::{SqlBoundItem, SqlBoundItemKind, SqlBoundQuery};
use no_mistakes_postgres_engine::{CatalogCoverage, SchemaCatalog};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

enum VisibleColumns {
    Owned(BTreeSet<String>),
    Shared(Arc<BTreeSet<String>>),
    Builtin(&'static no_mistakes_postgres_engine::catalog::BuiltinRelation),
}

impl VisibleColumns {
    fn presence(&self, column: &str) -> Option<bool> {
        match self {
            Self::Owned(names) => Some(names.contains(column)),
            Self::Shared(names) => Some(names.contains(column)),
            Self::Builtin(relation) => relation.column_presence(column),
        }
    }
}

pub(super) fn owners(items: &[SqlBoundItem], catalog: &SchemaCatalog) -> BTreeMap<String, usize> {
    let candidates: BTreeSet<_> = items
        .iter()
        .flat_map(|item| item.pins.iter())
        .filter(|pin| pin.unqualified_candidate)
        .map(|pin| pin.column.clone())
        .chain(
            items
                .iter()
                .flat_map(|item| item.bare_pin_candidates.iter())
                .filter(|candidate| candidate.unqualified_candidate)
                .map(|candidate| candidate.column.clone()),
        )
        .chain(items.iter().flat_map(|item| {
            item.qualified_values
                .iter()
                .filter(|(relation, _)| relation.is_none())
                .map(|(_, column)| column.clone())
        }))
        .collect();
    if candidates.is_empty() || catalog.relation_coverage() != CatalogCoverage::Complete {
        return BTreeMap::new();
    }
    let mut owners = BTreeMap::new();
    let mut ambiguous = BTreeSet::new();
    for (index, item) in items.iter().enumerate() {
        // A positional alias on a base table renames every catalog column. An opaque item, or a
        // derived item whose outputs are not a complete name list, may own any bare column.
        let Some(names) = visible_columns(item, catalog) else {
            return BTreeMap::new();
        };
        for column in &candidates {
            let presence = names.presence(column);
            if presence.is_none()
                || (presence == Some(true) && owners.insert(column.clone(), index).is_some())
            {
                ambiguous.insert(column.clone());
            }
        }
    }
    owners.retain(|column, _| !ambiguous.contains(column));
    owners
}

fn visible_columns(item: &SqlBoundItem, catalog: &SchemaCatalog) -> Option<VisibleColumns> {
    match &item.kind {
        SqlBoundItemKind::Table(name) => {
            if !item.column_aliases.is_empty() {
                return None;
            }
            match catalog.bounded_relation(name) {
                Some(table) => Some(VisibleColumns::Owned(
                    table
                        .columns
                        .iter()
                        .map(|column| column.name.clone())
                        .collect(),
                )),
                None => catalog
                    .view_column_names(name)
                    .map(VisibleColumns::Shared)
                    .or_else(|| catalog.builtin_relation(name).map(VisibleColumns::Builtin)),
            }
        }
        SqlBoundItemKind::Query(query) => query_columns(item, query).map(VisibleColumns::Owned),
        SqlBoundItemKind::Other | SqlBoundItemKind::Opaque => None,
    }
}

/// Column aliases are the complete visible list. Otherwise every output needs a name:
/// a wildcard or an unnamed expression can still hide the bare column.
fn query_columns(item: &SqlBoundItem, query: &SqlBoundQuery) -> Option<BTreeSet<String>> {
    if !item.column_aliases.is_empty() {
        return Some(item.column_aliases.iter().cloned().collect());
    }
    if query.outputs.is_empty() {
        return None;
    }
    query
        .outputs
        .iter()
        .map(|output| {
            output
                .name
                .clone()
                .or_else(|| output.source_column.as_ref().map(|(_, name)| name.clone()))
        })
        .collect()
}

#[cfg(test)]
mod tests;
