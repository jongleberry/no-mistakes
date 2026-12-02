use super::{bare_owner, catalog_name, RowOwner, SchemaCatalog};
use no_mistakes_postgres_sql::statement_facts::SqlViewValuesSortRead;

pub(super) fn reads_view(
    read: &SqlViewValuesSortRead,
    owns_column: &impl Fn(&str) -> Option<bool>,
    catalog: Option<&SchemaCatalog>,
) -> Option<bool> {
    let is_output = sort_output_exists(read, catalog);
    if is_output == Some(true) {
        return Some(false);
    }
    let owned = owns_column(&read.binding.name);
    if owned == Some(false) && !read.whole_row {
        return Some(false);
    }
    match bare_owner(&read.binding, owned, catalog)? {
        RowOwner::PeerColumn => Some(false),
        RowOwner::ViewRow if !read.whole_row => Some(false),
        RowOwner::ViewColumn | RowOwner::ViewRow => is_output.map(|exists| !exists),
    }
}

fn sort_output_exists(read: &SqlViewValuesSortRead, catalog: Option<&SchemaCatalog>) -> Option<bool> {
    let mut columns = read.width.known;
    let mut unknown = read.width.unknown;
    for relation in &read.width.relations {
        let width = catalog.and_then(|catalog| {
            let relation = catalog_name(catalog, relation);
            catalog.bounded_relation(&relation).map(|table| table.columns.len())
                .or_else(|| catalog.view_column_layout(&relation).map(|columns| columns.len()))
        });
        if let Some(width) = width {
            columns += width;
        } else {
            unknown = true;
        }
    }
    if columns >= read.ordinal {
        Some(true)
    } else {
        (!unknown).then_some(false)
    }
}
