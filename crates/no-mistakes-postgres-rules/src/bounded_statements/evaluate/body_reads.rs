use super::{correlated, ViewBounds};
use no_mistakes_postgres_engine::{SchemaCatalog, SqlBoundQuery, SqlQualifiedRead};
use std::borrow::Cow;

pub(super) fn project<'a>(
    query: &'a SqlBoundQuery,
    reads: &[SqlQualifiedRead],
    catalog: &SchemaCatalog,
    views: &ViewBounds,
) -> Cow<'a, SqlBoundQuery> {
    let approved: Vec<_> = reads
        .iter()
        .filter(|read| {
            read.outer_table.as_ref().is_none_or(|name| {
                catalog.relation(name).is_some() || catalog.view_relation(name).is_some()
            }) && super::qualified::reads_outer(std::slice::from_ref(read), catalog)
                && read.scopes.iter().all(|scope| {
                    !scope.unknown
                        && scope.tables.iter().all(|table| {
                            catalog.relation(table).is_some()
                                || catalog.view_relation(table).is_some()
                        })
                })
        })
        .cloned()
        .collect();
    if approved.is_empty() {
        Cow::Borrowed(query)
    } else {
        correlated::project(query, &approved, catalog, views)
    }
}
