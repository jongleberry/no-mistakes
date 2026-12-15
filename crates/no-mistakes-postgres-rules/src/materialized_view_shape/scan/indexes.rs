use super::{BTreeSet, CatalogIndexInfo, CatalogView, SchemaCatalog};
pub fn usable(index: &CatalogIndexInfo) -> bool {
    index.valid && index.ready && index.live
}

pub(super) fn index_problems(
    catalog: &SchemaCatalog,
    view: &CatalogView,
    minimum: u64,
) -> BTreeSet<String> {
    let mut messages = BTreeSet::new();
    let Some(indexes) = &view.indexes else {
        if catalog.from_migrations() {
            messages.insert(
                "cannot verify the required refresh and read indexes after migration replay; supply a complete schema catalog or a live database to verify which indexes remain"
                    .to_string(),
            );
        }
        return messages;
    };
    let indexes: Vec<_> = indexes
        .iter()
        .filter(|index| {
            usable(index) || catalog.migration_view_index_usable(&view.name, &index.name)
        })
        .collect();
    let unique = indexes.iter().any(|index| {
        index.unique
            && index.immediate
            && index.predicate.is_none()
            && !index.keys.is_empty()
            && index.keys.iter().all(|key| key.column.is_some())
    });
    if !unique {
        messages.insert(
            "missing a usable, nonpartial unique index on plain columns; add one to support REFRESH MATERIALIZED VIEW CONCURRENTLY"
                .to_string(),
        );
    }
    let additional = indexes.len().saturating_sub(usize::from(unique)) as u64;
    if additional < minimum {
        messages.insert(format!(
            "has {additional} additional indexes, needs at least {minimum}; add read indexes for ranking queries"
        ));
    }
    messages
}
